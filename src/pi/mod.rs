//! JSONL bridge to a user-owned PI installation. No model API or credential storage here.
mod budget;
pub mod launcher;
mod transport;
pub(crate) use budget::TransportBudget;
pub use transport::{Bridge, Event};

/// Maximum serialized UTF-8 JSONL record size, including its terminating LF.
pub(crate) const MAX_JSONL_RECORD_BYTES: usize = 8 * 1024 * 1024;

use serde_json::Value;

pub fn content_image_count(value: &Value) -> usize {
    value
        .as_array()
        .map(|blocks| {
            blocks
                .iter()
                .filter(|block| block["type"] == "image")
                .count()
        })
        .unwrap_or_default()
}

pub fn content_text(value: &Value) -> String {
    if let Some(text) = value.as_str() {
        return text.to_owned();
    }
    value
        .as_array()
        .map(|blocks| {
            blocks
                .iter()
                .filter(|b| b["type"] == "text")
                .filter_map(|b| b["text"].as_str())
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default()
}

pub(crate) mod commands;
pub(crate) mod packages;
mod queue;
mod tools;
pub use queue::{QueueLane, QueuedInput, queue_snapshot};

#[derive(Clone, Default)]
pub struct ToolRun {
    pub after_message: Option<usize>,
    pub id: String,
    pub name: String,
    pub input: String,
    pub output: String,
    pub finished: bool,
    pub error: bool,
    pub duration_ms: Option<u64>,
    /// Bounded, single-line input summary prepared on ingestion, never from output.
    pub target: String,
    /// Live execution only; historical unfinished calls must never become Running.
    pub active: bool,
    pub result_missing: bool,
    pub non_text_output: bool,
}

#[cfg(test)]
pub(crate) mod tests;
