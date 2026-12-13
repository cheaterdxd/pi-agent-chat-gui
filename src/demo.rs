//! In-memory preview data. None of these values are read from or applied to PI.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendMode {
    Message,
    Steer,
    FollowUp,
}
impl SendMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Message => "New task",
            Self::Steer => "Steer active run",
            Self::FollowUp => "Queue follow-up",
        }
    }

    pub fn purpose(self) -> &'static str {
        match self {
            Self::Message => "Start a new task in this conversation.",
            Self::Steer => "Adjust the task while the agent is working.",
            Self::FollowUp => "Keep this task in the session's queue.",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Thinking {
    #[default]
    Off,
    Low,
    Medium,
    High,
}
impl Thinking {
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
        }
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Engine {
    pub provider: usize,
    pub model: usize,
    pub thinking: Thinking,
}

pub struct Model {
    pub name: String,
    pub id: String,
    pub thinking: Vec<Thinking>,
}
impl Model {
    pub fn sample(name: &str, id: &str, reasoning: bool) -> Self {
        Self {
            name: name.into(),
            id: id.into(),
            thinking: if reasoning {
                vec![
                    Thinking::Off,
                    Thinking::Low,
                    Thinking::Medium,
                    Thinking::High,
                ]
            } else {
                vec![Thinking::Off]
            },
        }
    }
}

pub struct Provider {
    pub name: String,
    pub base_url: String,
    pub key_env: String,
    pub models: Vec<Model>,
}

pub fn providers() -> Vec<Provider> {
    vec![
        Provider {
            name: "Anthropic".into(),
            base_url: "https://api.anthropic.com".into(),
            key_env: "ANTHROPIC_API_KEY".into(),
            models: vec![
                Model::sample("Claude Sonnet 4.5", "claude-sonnet-4-5", true),
                Model::sample("Claude Haiku 4.5", "claude-haiku-4-5", false),
            ],
        },
        Provider {
            name: "OpenAI".into(),
            base_url: "https://api.openai.com/v1".into(),
            key_env: "OPENAI_API_KEY".into(),
            models: vec![
                Model::sample("GPT-5", "gpt-5", true),
                Model::sample("GPT-4.1", "gpt-4.1", false),
            ],
        },
        Provider {
            name: "Google".into(),
            base_url: "https://generativelanguage.googleapis.com".into(),
            key_env: "GEMINI_API_KEY".into(),
            models: vec![
                Model::sample("Gemini 2.5 Pro", "gemini-2.5-pro", true),
                Model::sample("Gemini 2.5 Flash", "gemini-2.5-flash", false),
            ],
        },
    ]
}

pub fn normalize_engine(mut engine: Engine, providers: &[Provider]) -> Engine {
    if engine.provider >= providers.len() {
        engine.provider = 0;
    }
    let models = &providers[engine.provider].models;
    if engine.model >= models.len() {
        engine.model = 0;
    }
    if !models[engine.model].thinking.contains(&engine.thinking) {
        engine.thinking = Thinking::Off;
    }
    engine
}

pub struct Project {
    pub id: String,
    pub name: String,
    pub folder: String,
    pub last_session: usize,
    pub default_profile: usize,
}

/// Profiles are reusable templates. Sessions hold a copy, not a live reference.
#[derive(Clone)]
pub struct HarnessProfile {
    pub name: String,
    pub default_engine: Engine,
    pub enabled_resources: Vec<bool>,
    pub instructions: String,
    pub auto_compact: bool,
}

pub fn profiles() -> Vec<HarnessProfile> {
    vec![
        HarnessProfile { name: "Development".into(), default_engine: Engine { thinking: Thinking::Medium, ..Engine::default() }, enabled_resources: vec![true, true, true, true, false, false, true], instructions: "Inspect first. Make targeted changes. Verify the result before reporting completion.".into(), auto_compact: true },
        HarnessProfile { name: "Research".into(), default_engine: Engine { provider: 1, ..Engine::default() }, enabled_resources: vec![true, false, false, false, false, false, true], instructions: "Collect sources, distinguish facts from assumptions, and cite evidence.".into(), auto_compact: true },
        HarnessProfile { name: "CTI analysis".into(), default_engine: Engine { provider: 2, thinking: Thinking::High, ..Engine::default() }, enabled_resources: vec![true, false, false, false, true, false, true], instructions: "Track provenance and confidence. Produce an actionable intelligence brief.".into(), auto_compact: true },
    ]
}

#[derive(Clone)]
pub struct Message {
    /// GUI-only identity. Streaming edits retain it; it is never a PI entry ID.
    pub id: u64,
    pub user: bool,
    pub text: String,
    pub image_count: usize,
    pub thinking: bool,
    pub tool_id: Option<String>,
    /// Ordered display fragments for mixed assistant content only.
    pub parts: Vec<Message>,
}
impl Message {
    pub fn new(user: bool, text: impl Into<String>) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            user,
            text: text.into(),
            image_count: 0,
            thinking: false,
            tool_id: None,
            parts: Vec::new(),
        }
    }
}

pub struct Session {
    pub id: String,
    pub project: usize,
    pub title: String,
    pub title_locked: bool,
    pub folder: String,
    pub engine: Engine,
    pub profile_id: usize,
    pub harness: HarnessProfile,
    pub messages: Vec<Message>,
    pub draft: String,
    pub queue: Vec<crate::pi::QueuedInput>,
    pub pi_file: Option<String>,
    pub recovered: Vec<String>,
    pub live_model: Option<String>,
    pub live_thinking: String,
    pub tools: Vec<crate::pi::ToolRun>,
    pub pinned: bool,
    pub archived: bool,
    // Derived from observed PI lifecycle only; never persisted.
    pub unseen: bool,
    pub last_run_error: bool,
}
impl Session {
    pub fn empty() -> Self {
        Self {
            id: crate::workspace::new_id(),
            project: 0,
            title: "New session".into(),
            title_locked: false,
            folder: "C:/Example/PI-GUI".into(),
            engine: Engine::default(),
            profile_id: 0,
            harness: profiles().remove(0),
            messages: Vec::new(),
            draft: String::new(),
            queue: Vec::new(),
            pi_file: None,
            recovered: Vec::new(),
            live_model: None,
            live_thinking: String::new(),
            tools: Vec::new(),
            pinned: false,
            archived: false,
            unseen: false,
            last_run_error: false,
        }
    }
    pub fn in_project(
        project: usize,
        folder: &str,
        profile_id: usize,
        profile: &HarnessProfile,
    ) -> Self {
        Self {
            project,
            folder: folder.into(),
            engine: profile.default_engine,
            profile_id,
            harness: profile.clone(),
            ..Self::empty()
        }
    }
    /// A reconnect may reload the same displayed history. Reuse identities for
    /// its unchanged prefix/suffix, without treating text as a globally unique ID.
    pub fn replace_messages(&mut self, mut messages: Vec<Message>) {
        let same = |a: &Message, b: &Message| {
            a.user == b.user && a.text == b.text && a.image_count == b.image_count
        };
        let prefix = self
            .messages
            .iter()
            .zip(&messages)
            .take_while(|(a, b)| same(a, b))
            .count();
        let suffix = self.messages[prefix..]
            .iter()
            .rev()
            .zip(messages[prefix..].iter().rev())
            .take_while(|(a, b)| same(a, b))
            .count();
        for (old, new) in self.messages[..prefix].iter().zip(&mut messages[..prefix]) {
            new.id = old.id;
            for (part, prior) in new.parts.iter_mut().zip(&old.parts) {
                part.id = prior.id;
            }
        }
        let old_start = self.messages.len() - suffix;
        let new_start = messages.len() - suffix;
        for (old, new) in self.messages[old_start..]
            .iter()
            .zip(&mut messages[new_start..])
        {
            new.id = old.id;
            for (part, prior) in new.parts.iter_mut().zip(&old.parts) {
                part.id = prior.id;
            }
        }
        self.messages = messages;
    }

    pub fn send(&mut self, mode: SendMode) -> bool {
        let text = self.draft.trim().to_owned();
        if text.is_empty() {
            return false;
        }
        self.draft.clear();
        if mode == SendMode::FollowUp {
            self.queue.push(crate::pi::QueuedInput {
                lane: if mode == SendMode::Steer {
                    crate::pi::QueueLane::Steering
                } else {
                    crate::pi::QueueLane::FollowUp
                },
                text,
            });
            return false;
        }
        if self.messages.is_empty() && !self.title_locked {
            self.title = text.chars().take(36).collect();
            self.title_locked = true;
        }
        self.messages.push(Message::new(true, text));
        true
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ResourceKind {
    Tool,
    Skill,
    Extension,
    Mcp,
}
impl ResourceKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Tool => "Tools",
            Self::Skill => "Skills",
            Self::Extension => "Extensions",
            Self::Mcp => "MCP servers",
        }
    }
    pub fn purpose(self) -> &'static str {
        match self {
            Self::Tool => "Actions the agent can perform on your behalf.",
            Self::Skill => "Instructions loaded when a task needs specialist knowledge.",
            Self::Extension => "Commands, dialogs and hooks that change agent behavior.",
            Self::Mcp => "External servers that provide extra tools to the agent.",
        }
    }
}

pub struct Resource {
    pub kind: ResourceKind,
    pub name: &'static str,
    pub description: &'static str,
    pub source: &'static str,
    pub project: Option<usize>,
    pub command: Option<&'static str>,
}
impl Resource {
    pub fn visible(&self, project: usize) -> bool {
        self.project.is_none_or(|id| id == project)
    }
}

pub fn resources() -> Vec<Resource> {
    vec![
        Resource {
            kind: ResourceKind::Tool,
            name: "read",
            description: "Read files and inspect attached images.",
            source: "PI built-in",
            project: None,
            command: None,
        },
        Resource {
            kind: ResourceKind::Tool,
            name: "edit",
            description: "Make targeted changes to files during a task.",
            source: "PI built-in",
            project: None,
            command: None,
        },
        Resource {
            kind: ResourceKind::Tool,
            name: "bash",
            description: "Run shell commands with your account permissions.",
            source: "PI built-in",
            project: None,
            command: None,
        },
        Resource {
            kind: ResourceKind::Skill,
            name: "frontend-design",
            description: "Guide layout, typography and visual design decisions.",
            source: "Project / .agents/skills",
            project: Some(0),
            command: Some("/skill:frontend-design "),
        },
        Resource {
            kind: ResourceKind::Skill,
            name: "cti-analyst",
            description: "Structure threat intelligence collection and reporting.",
            source: "Project / .agents/skills",
            project: Some(1),
            command: Some("/skill:cti-analyst "),
        },
        Resource {
            kind: ResourceKind::Extension,
            name: "project-notes",
            description: "Sample custom command that adds project notes to a session.",
            source: "Project / .pi/extensions",
            project: Some(0),
            command: Some("/project-note "),
        },
        Resource {
            kind: ResourceKind::Mcp,
            name: "playwright",
            description: "Give the agent browser navigation and page-testing tools.",
            source: "User / .pi/agent/mcp.json",
            project: None,
            command: None,
        },
    ]
}

pub fn workspace() -> (Vec<Project>, Vec<Session>) {
    let projects = vec![
        Project {
            id: crate::workspace::new_id(),
            name: "PI GUI".into(),
            folder: "C:/Example/PI-GUI".into(),
            last_session: 0,
            default_profile: 0,
        },
        Project {
            id: crate::workspace::new_id(),
            name: "Example project".into(),
            folder: "C:/Example/Another-Project".into(),
            last_session: 3,
            default_profile: 2,
        },
    ];
    let profiles = profiles();
    let mut first = Session::in_project(0, &projects[0].folder, 0, &profiles[0]);
    first.title = "UI layout review".into();
    first.messages = vec![
        Message::new(
            true,
            "Review the layout and make each panel's purpose clear.",
        ),
        Message::new(
            false,
            "Projects selects the working folder. Sessions lists separate conversations in that project. This Conversation panel shows your messages, agent replies and tool activity.",
        ),
        Message::new(
            false,
            "Choose a model beside Send. Open Session for details or Run & queue for progress. These messages and tool entries are preview examples.",
        ),
    ];
    first.tools = [
        (
            "read",
            serde_json::json!({"path":"docs/IMPLEMENTATION_PLAN.md"}),
            "Synthetic plan excerpt. No file was read.",
            false,
            Some(12),
        ),
        (
            "bash",
            serde_json::json!({"command":"pi --version"}),
            "Synthetic version output. No command was executed.",
            false,
            Some(84),
        ),
        (
            "read",
            serde_json::json!({"path":"D:/dự án/ghi chú thiếu.txt"}),
            "Synthetic error: file not found. No file was accessed.",
            true,
            None,
        ),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (name, args, text, error, duration_ms))| {
        let mut tool = crate::pi::ToolRun {
            id: format!("demo-tool-{index}"),
            after_message: Some(2),
            name: name.into(),
            error,
            duration_ms,
            ..Default::default()
        };
        tool.set_input(&args);
        tool.set_result(
            &serde_json::json!({"content":[{"type":"text","text":text}]}),
            true,
        );
        tool
    })
    .collect();
    first.queue = vec!["Check memory use with a long conversation".into()];
    let mut second = Session::in_project(0, &projects[0].folder, 0, &profiles[0]);
    second.title = "Review the RPC lifecycle".into();
    second.messages.push(Message::new(false, "Preview session: accepted prompts and completed runs are different states. This conversation has its own model, draft and queue."));
    let mut third = Session::in_project(0, &projects[0].folder, 1, &profiles[1]);
    third.title = "Explore harness resources".into();
    third.messages.push(Message::new(false, "Open App settings > Agent profiles to configure reusable agent setups. Session setup > View details shows a read-only snapshot for this session. The resource catalog is illustrative, not discovered from PI."));
    let mut fourth = Session::in_project(1, &projects[1].folder, 2, &profiles[2]);
    fourth.title = "Example conversation".into();
    fourth.messages.push(Message::new(false, "This is an illustrative second project, not an app feature. It shows how projects keep their sessions separate. Add your own project in App settings > Projects; folders in this preview are not validated."));
    (projects, vec![first, second, third, fourth])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blank_message_is_not_submitted() {
        let mut s = Session::empty();
        s.draft = " \n ".into();
        assert!(!s.send(SendMode::Message));
        assert!(s.messages.is_empty());
    }
    #[test]
    fn follow_up_is_queued_not_executed() {
        let mut s = Session::empty();
        s.draft = "Next task".into();
        assert!(!s.send(SendMode::FollowUp));
        assert_eq!(s.queue, [crate::pi::QueuedInput::from("Next task")]);
        assert!(s.messages.is_empty());
    }
    #[test]
    fn unicode_title_and_draft_are_preserved() {
        let mut s = Session::empty();
        s.draft = "Kiểm tra giao diện tiếng Việt".into();
        assert!(s.send(SendMode::Message));
        assert_eq!(s.title, "Kiểm tra giao diện tiếng Việt");
    }
    #[test]
    fn unsupported_thinking_is_reset() {
        let p = providers();
        let e = Engine {
            provider: 0,
            model: 1,
            thinking: Thinking::High,
        };
        assert_eq!(normalize_engine(e, &p).thinking, Thinking::Off);
    }
    #[test]
    fn resources_respect_project_scope() {
        let r = resources();
        assert!(r[3].visible(0));
        assert!(!r[3].visible(1));
        assert!(r[6].visible(0) && r[6].visible(1));
    }
}
