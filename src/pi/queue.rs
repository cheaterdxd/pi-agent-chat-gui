use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueueLane {
    Steering,
    FollowUp,
}
impl QueueLane {
    pub fn label(self) -> &'static str {
        match self {
            Self::Steering => "Steering",
            Self::FollowUp => "Follow-up",
        }
    }
}

/// A display snapshot, not a mutable backend item identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueuedInput {
    pub lane: QueueLane,
    pub text: String,
}
impl From<&str> for QueuedInput {
    fn from(text: &str) -> Self {
        Self {
            lane: QueueLane::FollowUp,
            text: text.into(),
        }
    }
}

/// Queue events are complete snapshots; reject malformed ones all-or-nothing.
pub fn queue_snapshot(value: &Value) -> Option<Vec<QueuedInput>> {
    let mut result = Vec::new();
    for (key, lane) in [
        ("steering", QueueLane::Steering),
        ("followUp", QueueLane::FollowUp),
    ] {
        for item in value[key].as_array()? {
            result.push(QueuedInput {
                lane,
                text: item.as_str()?.into(),
            });
        }
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn snapshots_keep_lane_order_duplicates_and_exact_text_without_inventing_ids() {
        let queue = queue_snapshot(
            &json!({"steering":["same 😀","same 😀"],"followUp":["same 😀","\r\n  exact\n"]}),
        )
        .unwrap();
        assert_eq!(queue.len(), 4);
        assert_eq!(queue[0].lane, QueueLane::Steering);
        assert_eq!(queue[1], queue[0]);
        assert_eq!(queue[2].lane, QueueLane::FollowUp);
        assert_eq!(queue[3].text, "\r\n  exact\n");
        assert!(queue_snapshot(&json!({"steering":["keep",9],"followUp":[]})).is_none());
        assert!(queue_snapshot(&json!({"steering":[]})).is_none());
        assert!(
            queue_snapshot(&json!({"steering":[],"followUp":[]}))
                .unwrap()
                .is_empty()
        );
    }
}
