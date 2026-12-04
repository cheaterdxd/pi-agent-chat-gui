use serde_json::Value;
use std::collections::HashSet;

pub const MAX_COMMANDS: usize = 2_048;
const MAX_NAME_CHARS: usize = 128;
const MAX_DESCRIPTION_CHARS: usize = 240;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub name: String,
    pub description: String,
    pub source: Source,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Extension,
    Prompt,
    Skill,
    Other,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Self::Extension => "Extension",
            Self::Prompt => "Prompt",
            Self::Skill => "Skill",
            Self::Other => "PI command",
        }
    }
}

/// Parse only the bounded public command metadata returned by PI. Paths and other
/// sourceInfo fields are intentionally not retained or displayed.
pub fn parse_catalog(data: &Value) -> Result<Vec<Command>, &'static str> {
    let commands = data
        .get("commands")
        .and_then(Value::as_array)
        .ok_or("PI returned an invalid slash-command catalog.")?;
    let mut result = Vec::with_capacity(commands.len().min(MAX_COMMANDS));
    let mut names = HashSet::with_capacity(commands.len().min(MAX_COMMANDS));
    for item in commands.iter().take(MAX_COMMANDS) {
        let Some(name) = item.get("name").and_then(Value::as_str) else {
            continue;
        };
        let name = name.trim().trim_start_matches('/');
        if name.is_empty()
            || name.chars().count() > MAX_NAME_CHARS
            || !name
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | ':'))
            || !names.insert(name.to_owned())
        {
            continue;
        }
        let description = item
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim();
        let description: String = description.chars().take(MAX_DESCRIPTION_CHARS).collect();
        let source = match item.get("source").and_then(Value::as_str) {
            Some("extension") => Source::Extension,
            Some("prompt") => Source::Prompt,
            Some("skill") => Source::Skill,
            _ => Source::Other,
        };
        result.push(Command {
            name: name.to_owned(),
            description,
            source,
        });
    }
    Ok(result)
}

/// Case-insensitive ranked substring search. Ties preserve the source's order,
/// making the menu deterministic without changing PI's precedence ordering.
pub fn search<'a>(commands: &'a [Command], query: &str, limit: usize) -> Vec<&'a Command> {
    let query = query.trim().to_lowercase();
    let mut ranked = commands
        .iter()
        .enumerate()
        .filter_map(|(index, command)| {
            let name = command.name.to_lowercase();
            let description = command.description.to_lowercase();
            let rank = if query.is_empty() || name == query {
                0
            } else if name.starts_with(&query) {
                1
            } else if name.contains(&query) {
                2
            } else if description.contains(&query) {
                3
            } else {
                return None;
            };
            Some((rank, index, command))
        })
        .collect::<Vec<_>>();
    ranked.sort_by_key(|(rank, index, _)| (*rank, *index));
    ranked
        .into_iter()
        .take(limit)
        .map(|(_, _, command)| command)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_bounded_metadata_and_discards_duplicate_or_invalid_names() {
        let data = json!({"commands":[
            {"name":"skill:rust","description":"A skill","source":"skill","sourceInfo":{"path":"private/path"}},
            {"name":"/review","description":"Review current work","source":"extension"},
            {"name":"review","source":"prompt"},
            {"name":"bad command","source":"extension"},
            {"description":"missing name"}
        ]});
        let commands = parse_catalog(&data).unwrap();
        assert_eq!(commands.len(), 2);
        assert_eq!(commands[0].name, "skill:rust");
        assert_eq!(commands[0].source, Source::Skill);
        assert_eq!(commands[1].name, "review");
        assert_eq!(commands[1].source, Source::Extension);
        assert!(parse_catalog(&json!({})).is_err());
    }

    #[test]
    fn search_ranks_prefix_before_substring_and_description() {
        let commands = parse_catalog(&json!({"commands":[
            {"name":"deploy-now","description":"build"},
            {"name":"x-deploy","description":"build"},
            {"name":"release","description":"deploy safely"}
        ]}))
        .unwrap();
        let names = search(&commands, "deploy", 5)
            .into_iter()
            .map(|entry| entry.name.as_str())
            .collect::<Vec<_>>();
        assert_eq!(names, ["deploy-now", "x-deploy", "release"]);
    }
}
