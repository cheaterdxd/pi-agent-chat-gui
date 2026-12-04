//! Tool display metadata, derived only when PI supplies input/results.
use super::{ToolRun, content_text};
use serde_json::Value;

const SUMMARY_CHARS: usize = 160;

/// Bound work and allocation even for very large file names/commands. Preserve
/// Unicode scalar boundaries and make control characters harmless in one row.
pub(super) fn single_line(text: &str, limit: usize) -> String {
    let mut chars = text.chars();
    let mut summary: String = chars
        .by_ref()
        .take(limit)
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect();
    if chars.next().is_some() {
        summary.push('…');
    }
    summary
}

impl ToolRun {
    pub fn set_input(&mut self, args: &Value) {
        if args.is_null() {
            return;
        }
        self.input = serde_json::to_string_pretty(args).unwrap_or_default();
        let keys: &[&str] = match self.name.as_str() {
            "bash" => &["command"],
            "grep" => &["pattern", "path"],
            "read" | "write" | "edit" | "ls" => &["path"],
            "find" => &["pattern", "path"],
            _ => &[
                "path",
                "file_path",
                "filePath",
                "command",
                "query",
                "pattern",
                "url",
            ],
        };
        // At most two bounded fields; never summarize write content, an edit's
        // replacement text, a whole argument object, or a tool's output.
        let fields: Vec<_> = keys
            .iter()
            .filter_map(|key| args[*key].as_str())
            .filter(|text| !text.is_empty())
            .take(2)
            .map(|text| single_line(text, SUMMARY_CHARS))
            .collect();
        self.target = single_line(&fields.join("  "), SUMMARY_CHARS);
    }

    pub fn set_result(&mut self, result: &Value, final_result: bool) {
        let missing = result.is_null();
        if !missing {
            self.output = content_text(&result["content"]);
            self.non_text_output = result["content"]
                .as_array()
                .is_some_and(|blocks| blocks.iter().any(|block| block["type"] != "text"));
        }
        if final_result {
            self.finished = true;
            self.active = false;
            self.result_missing = missing;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn summaries_use_tool_arguments_and_bound_unicode_without_write_content() {
        for (name, args, expected) in [
            (
                "read",
                json!({"path":"D:/dự án/ghi chú 😀.txt"}),
                "D:/dự án/ghi chú 😀.txt",
            ),
            (
                "bash",
                json!({"command":"printf 'tiếng Việt'\nnext\tline"}),
                "printf 'tiếng Việt' next line",
            ),
            ("grep", json!({"pattern":"lỗi", "path":"src"}), "lỗi  src"),
            (
                "write",
                json!({"path":"notes.txt", "content":"PRIVATE CONTENT"}),
                "notes.txt",
            ),
            (
                "custom",
                json!({"query":"Truy vấn", "body":"PRIVATE CONTENT"}),
                "Truy vấn",
            ),
        ] {
            let mut tool = ToolRun {
                name: name.into(),
                ..Default::default()
            };
            tool.set_input(&args);
            assert_eq!(tool.target, expected);
            assert!(!tool.target.contains("PRIVATE CONTENT"));
        }
        let mut tool = ToolRun {
            name: "bash".into(),
            ..Default::default()
        };
        tool.set_input(&json!({"command":"😀".repeat(10_000)}));
        assert_eq!(tool.target.chars().count(), SUMMARY_CHARS + 1);
        assert!(tool.target.ends_with('…'));
        let target = tool.target.clone();
        tool.set_input(&Value::Null);
        assert_eq!(tool.target, target);
        tool.set_input(&json!({"unknown":"not summarized"}));
        assert!(tool.target.is_empty());
    }

    #[test]
    fn final_results_replace_partial_text_and_missing_results_preserve_it() {
        let mut tool = ToolRun {
            active: true,
            ..Default::default()
        };
        tool.set_result(
            &json!({"content":[{"type":"text","text":"partial 😀"}]}),
            false,
        );
        assert!(tool.active && !tool.finished);
        tool.set_result(&Value::Null, true);
        assert!(tool.finished && !tool.active && tool.result_missing);
        assert_eq!(tool.output, "partial 😀");
        tool.set_result(
            &json!({"content":[{"type":"text","text":"final\r\nexact\n"}]}),
            true,
        );
        assert_eq!(tool.output, "final\r\nexact\n");
        assert!(!tool.result_missing);
        tool.set_result(
            &json!({"content":[{"type":"image","data":"not decoded"}]}),
            true,
        );
        assert!(tool.non_text_output && tool.output.is_empty());
        tool.set_result(&json!({"content":[]}), true);
        assert!(!tool.non_text_output && !tool.result_missing);
    }
}
