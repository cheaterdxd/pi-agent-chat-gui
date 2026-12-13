//! Plain text owned by one PI runtime. Missing payload clears the matching key.
use super::{BTreeMap, Value};

#[derive(Default, Debug)]
pub(in crate::app) struct ExtensionText {
    pub statuses: BTreeMap<String, String>,
    pub widgets: BTreeMap<String, String>,
}

impl ExtensionText {
    pub(super) fn apply(&mut self, record: &Value) {
        let widget = record["method"] == "setWidget";
        let (entries, key, field) = if widget {
            (&mut self.widgets, "widgetKey", "widgetLines")
        } else {
            (&mut self.statuses, "statusKey", "statusText")
        };
        let Some(key) = record[key]
            .as_str()
            .filter(|k| valid(k) && !k.trim().is_empty())
        else {
            return;
        };
        let Some(value) = record.get(field) else {
            entries.remove(key);
            return;
        };
        if entries.len() >= 16 && !entries.contains_key(key) {
            return;
        }
        let text = if widget {
            let Some(lines) = value.as_array().filter(|lines| lines.len() <= 16) else {
                return;
            };
            let Some(lines) = lines
                .iter()
                .map(|line| line.as_str().filter(|s| valid(s)))
                .collect::<Option<Vec<_>>>()
            else {
                return;
            };
            lines.join("\n")
        } else {
            let Some(text) = value.as_str().filter(|s| valid(s)) else {
                return;
            };
            text.to_owned()
        };
        if text.trim().is_empty() {
            entries.remove(key);
        } else {
            entries.insert(key.to_owned(), text);
        }
    }
}

fn valid(text: &str) -> bool {
    text.len() <= 256 && !text.chars().any(char::is_control)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn bounded_updates_and_clears_are_independent() {
        let mut state = ExtensionText::default();
        for n in 0..20 {
            state.apply(&json!({"method":"setStatus","statusKey":n.to_string(),"statusText":"ok"}));
        }
        assert_eq!(state.statuses.len(), 16);
        state.apply(&json!({"method":"setStatus","statusKey":"0","statusText":"updated"}));
        for invalid in [json!(false), json!("x".repeat(257)), json!("\u{1b}[31m")] {
            state.apply(&json!({"method":"setStatus","statusKey":"0","statusText":invalid}));
        }
        assert_eq!(state.statuses["0"], "updated");
        state.apply(&json!({"method":"setWidget","widgetKey":"0","widgetLines":["a","b"]}));
        state.apply(&json!({"method":"setWidget","widgetKey":"0","widgetLines":["other",0]}));
        state.apply(&json!({"method":"setStatus","statusKey":"0"}));
        assert!(!state.statuses.contains_key("0"));
        assert_eq!(state.widgets["0"], "a\nb");
        state.apply(&json!({"method":"setWidget","widgetKey":"0"}));
        assert!(state.widgets.is_empty());
    }
}
