use crate::theme;
use eframe::egui::{FontId, TextFormat, text::LayoutJob};
use pulldown_cmark::{Event, HeadingLevel, Parser, Tag, TagEnd};

// One label keeps wrapping and drag selection continuous across style changes.
pub(super) fn response(source: &str, dark: bool) -> LayoutJob {
    let mut job = LayoutJob::default();
    let body = TextFormat {
        font_id: FontId::proportional(15.0),
        color: theme::ink(dark),
        ..Default::default()
    };
    let code = TextFormat {
        font_id: FontId::monospace(14.0),
        background: theme::paper(dark),
        ..body.clone()
    };
    let mut format = body.clone();
    let mut stack = Vec::new();
    let mut lists = Vec::new();
    let mut breaks = 0;
    for event in Parser::new(source) {
        if breaks > 0 && !matches!(event, Event::End(_)) {
            let existing = job
                .text
                .bytes()
                .rev()
                .take(2)
                .take_while(|&b| b == b'\n')
                .count();
            for _ in existing..breaks {
                job.append("\n", 0.0, body.clone());
            }
            breaks = 0;
        }
        match event {
            Event::Start(tag) => {
                stack.push(format.clone());
                match tag {
                    Tag::Strong => format.font_id.family = theme::semibold(),
                    Tag::Emphasis => format.italics = true,
                    Tag::Heading { level, .. } => {
                        let size = match level {
                            HeadingLevel::H1 => 20.0,
                            HeadingLevel::H2 => 18.0,
                            _ => 16.0,
                        };
                        format.font_id = FontId::new(size, theme::semibold());
                    }
                    Tag::CodeBlock(_) => format = code.clone(),
                    Tag::BlockQuote(_) => job.append("│ ", 0.0, body.clone()),
                    Tag::List(start) => {
                        if !lists.is_empty() && !job.text.ends_with('\n') {
                            job.append("\n", 0.0, body.clone());
                        }
                        lists.push(start);
                    }
                    Tag::Item => {
                        let indent = 14.0 * lists.len().saturating_sub(1).min(8) as f32;
                        if let Some(Some(n)) = lists.last_mut() {
                            job.append(&format!("{n}. "), indent, body.clone());
                            *n += 1;
                        } else {
                            job.append("• ", indent, body.clone());
                        }
                    }
                    _ => {}
                }
            }
            Event::End(tag) => {
                format = stack.pop().unwrap_or_else(|| body.clone());
                match tag {
                    TagEnd::List(_) => {
                        lists.pop();
                        breaks = if lists.is_empty() { 2 } else { 1 };
                    }
                    TagEnd::Item => breaks = 1,
                    TagEnd::Paragraph
                    | TagEnd::Heading(_)
                    | TagEnd::CodeBlock
                    | TagEnd::HtmlBlock => breaks = 2,
                    _ => {}
                }
            }
            Event::Text(text) | Event::Html(text) | Event::InlineHtml(text) => {
                job.append(&text, 0.0, format.clone())
            }
            Event::Code(text) => job.append(&text, 0.0, code.clone()),
            Event::SoftBreak | Event::HardBreak => job.append("\n", 0.0, format.clone()),
            Event::Rule => {
                job.append("────────", 0.0, body.clone());
                breaks = 2;
            }
            _ => {}
        }
    }
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streaming_strong_preserves_unfinished_and_literal_markers() {
        for dark in [false, true] {
            assert_eq!(response("Xin **chào", dark).text, "Xin **chào");
            let job = response("Xin **chào** `**`!", dark);
            assert_eq!(job.text, "Xin chào **!");
            let bold = &job.sections[1];
            assert_eq!(&job.text[bold.byte_range.clone()], "chào");
            assert_eq!(bold.format.font_id.family, theme::semibold());
            assert_eq!(
                job.sections.last().unwrap().format.font_id,
                FontId::proportional(15.0)
            );
        }
    }

    #[test]
    fn blocks_remain_separate_and_code_is_literal() {
        let job = response("## Tên\n\n- **Một**\n- *Hai*\n\n```txt\n**ba**\n```", false);
        assert_eq!(job.text, "Tên\n\n• Một\n• Hai\n\n**ba**\n");
        assert!(job.sections.iter().any(|s| s.format.italics));
        assert_eq!(
            job.sections.last().unwrap().format.font_id,
            FontId::monospace(14.0)
        );
    }
}
