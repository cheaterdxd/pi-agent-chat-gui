use super::*;

pub(super) fn register_call(tools: &mut Vec<ToolRun>, block: &Value) {
    let Some(id) = block["id"].as_str().filter(|id| !id.is_empty()) else {
        return;
    };
    if tools.iter().any(|t| t.id == id) {
        return;
    }
    let mut tool = ToolRun {
        id: id.into(),
        name: block["name"].as_str().unwrap_or_default().into(),
        ..Default::default()
    };
    tool.set_input(&block["arguments"]);
    tools.push(tool);
}

fn fragment(block: &Value) -> Option<Message> {
    let mut part = Message::new(false, "");
    match block["type"].as_str()? {
        "text" => part.text = block["text"].as_str()?.into(),
        "thinking" if block["redacted"] != true => {
            part.thinking = true;
            part.text = block["thinking"].as_str()?.into();
        }
        "toolCall" => part.tool_id = Some(block["id"].as_str().filter(|id| !id.is_empty())?.into()),
        _ => return None,
    }
    Some(part)
}

pub(super) fn set_parts(entry: &mut Message, record: &Value) {
    if entry.user {
        return;
    }
    let Some(blocks) = record["content"].as_array() else {
        entry.parts.clear();
        return;
    };
    if !blocks
        .iter()
        .any(|b| matches!(b["type"].as_str(), Some("thinking" | "toolCall")))
    {
        entry.parts.clear();
        return;
    }
    let mut parts: Vec<_> = blocks.iter().filter_map(fragment).collect();
    if let Some(error) = record["errorMessage"].as_str() {
        parts.push(Message::new(false, format!("PI error: {error}")));
    }
    for (new, old) in parts.iter_mut().zip(&entry.parts) {
        if new.thinking == old.thinking && new.tool_id == old.tool_id {
            new.id = old.id;
        }
    }
    entry.parts = parts;
}

pub(super) fn start(entry: &mut Message, record: &Value, live: &mut Live) {
    set_parts(entry, record);
    if !entry.user {
        live.blocks.extend(
            record["content"]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
                .filter_map(|(i, b)| Some((i as u64, fragment(b)?))),
        );
    }
}

pub(super) fn update(entry: &mut Message, event: &Value, live: &mut Live) {
    if entry.user {
        return;
    }
    let index = event["contentIndex"].as_u64().unwrap_or(0);
    match event["type"].as_str() {
        Some(kind @ ("text_delta" | "text_end" | "thinking_delta" | "thinking_end")) => {
            let part = live
                .blocks
                .entry(index)
                .or_insert_with(|| Message::new(false, ""));
            part.thinking = kind.starts_with("thinking");
            if kind.ends_with("_end") {
                if let Some(text) = event["content"].as_str() {
                    part.text = text.into();
                }
            } else {
                part.text
                    .push_str(event["delta"].as_str().unwrap_or_default());
            }
        }
        Some("toolcall_end") => {
            if let Some(part) = fragment(&event["toolCall"]) {
                live.blocks.insert(index, part);
            }
        }
        _ => return,
    }
    entry.text = live
        .blocks
        .values()
        .filter(|p| !p.thinking && p.tool_id.is_none())
        .map(|p| p.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    entry.parts = if live
        .blocks
        .values()
        .any(|p| p.thinking || p.tool_id.is_some())
    {
        live.blocks.values().cloned().collect()
    } else {
        Vec::new()
    };
}
