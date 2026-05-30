use std::fmt::{Display, Formatter};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AgentKind {
    Claude,
    Copilot,
}

impl Display for AgentKind {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Claude => f.write_str("claude"),
            Self::Copilot => f.write_str("copilot"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionStatus {
    Active,
    NeedsInput,
    Inactive,
    ResumeFailed,
}

impl Display for SessionStatus {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Active => f.write_str("active"),
            Self::NeedsInput => f.write_str("needs-input"),
            Self::Inactive => f.write_str("inactive"),
            Self::ResumeFailed => f.write_str("resume-failed"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingPrompt {
    pub prompt: String,
    pub submit_key: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HookEventKind {
    NeedsInput,
    SessionStarted,
    SessionEnded,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookEvent {
    pub pane_id: u32,
    pub workspace: String,
    pub cwd: PathBuf,
    pub agent: AgentKind,
    pub event_kind: HookEventKind,
    pub prompt: Option<PendingPrompt>,
    pub is_restorable: bool,
    pub command: Option<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PanelSnapshot {
    pub zellij_session: String,
    pub sessions: Vec<SessionRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionRecord {
    pub pane_id: u32,
    pub workspace: String,
    pub cwd: PathBuf,
    pub agent: AgentKind,
    pub status: SessionStatus,
    pub is_restorable: bool,
    pub command: Option<Vec<String>>,
    pub prompt: Option<PendingPrompt>,
    pub last_error: Option<String>,
}

impl SessionRecord {
    pub fn tracked(
        pane_id: u32,
        workspace: impl Into<String>,
        cwd: PathBuf,
        agent: AgentKind,
        status: SessionStatus,
        is_restorable: bool,
        command: Option<Vec<String>>,
    ) -> Self {
        Self {
            pane_id,
            workspace: workspace.into(),
            cwd,
            agent,
            status,
            is_restorable,
            command,
            prompt: None,
            last_error: None,
        }
    }
}
