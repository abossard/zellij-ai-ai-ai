use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use thiserror::Error;
use zellij_tile::prelude::BareKey;

use crate::input::InputBuffer;
use crate::integrations::{HookPayloadError, normalize_hook_payload};
use crate::model::{
    AgentKind, HookEvent, HookEventKind, PanelSnapshot, SessionRecord, SessionStatus,
};
use crate::persistence::{PersistenceError, load_snapshot, save_snapshot};
use crate::render::render_panel;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchRequest {
    pub pane_id_hint: Option<u32>,
    pub workspace: String,
    pub cwd: PathBuf,
    pub agent: AgentKind,
    pub command: Vec<String>,
}

pub trait CommandDispatcher {
    fn write_chars_to_pane(&mut self, pane_id: u32, text: &str) -> Result<(), String>;
    fn open_command_pane(&mut self, request: LaunchRequest) -> Result<u32, String>;
}

#[derive(Debug, Error)]
pub enum SubmitError {
    #[error("no pending prompt is available")]
    MissingPrompt,
    #[error("hook payload for pane {0} is stale")]
    StalePane(u32),
    #[error("failed to write answer to pane {0}: {1}")]
    Dispatch(u32, String),
}

#[derive(Debug, Error)]
pub enum ResumeError {
    #[error("snapshot error: {0}")]
    Snapshot(#[from] PersistenceError),
}

#[derive(Default)]
pub struct PanelController {
    sessions: BTreeMap<u32, SessionRecord>,
    input_buffer: InputBuffer,
    active_prompt_pane: Option<u32>,
    notices: Vec<String>,
}

impl PanelController {
    pub fn from_sessions(sessions: Vec<SessionRecord>) -> Self {
        let active_prompt_pane = sessions
            .iter()
            .find(|session| session.status == SessionStatus::NeedsInput)
            .map(|session| session.pane_id);
        let sessions = sessions
            .into_iter()
            .map(|session| (session.pane_id, session))
            .collect();
        Self {
            sessions,
            input_buffer: InputBuffer::default(),
            active_prompt_pane,
            notices: Vec::new(),
        }
    }

    pub fn handle_key(&mut self, key: BareKey) -> bool {
        self.input_buffer.apply_key(key)
    }

    pub fn ingest_pipe_payload(&mut self, payload: &str) -> Result<(), HookPayloadError> {
        let event = normalize_hook_payload(payload)?;
        self.apply_hook_event(event);
        Ok(())
    }

    pub fn session(&self, pane_id: u32) -> Option<&SessionRecord> {
        self.sessions.get(&pane_id)
    }

    pub fn submit_answer<D: CommandDispatcher>(
        &mut self,
        dispatcher: &mut D,
    ) -> Result<(), SubmitError> {
        let pane_id = self
            .active_prompt_pane
            .or_else(|| {
                self.sessions
                    .values()
                    .find(|session| session.status == SessionStatus::NeedsInput)
                    .map(|session| session.pane_id)
            })
            .ok_or(SubmitError::MissingPrompt)?;

        let session = self
            .sessions
            .get_mut(&pane_id)
            .ok_or(SubmitError::MissingPrompt)?;
        if session.status != SessionStatus::NeedsInput {
            return Err(SubmitError::StalePane(pane_id));
        }
        let prompt = session.prompt.clone().ok_or(SubmitError::MissingPrompt)?;
        let answer = format!("{}{}", self.input_buffer.value(), prompt.submit_key);
        dispatcher
            .write_chars_to_pane(pane_id, &answer)
            .map_err(|error| {
                session.status = SessionStatus::Inactive;
                session.prompt = None;
                session.last_error = Some(error.clone());
                self.active_prompt_pane = None;
                self.input_buffer.clear();
                SubmitError::Dispatch(pane_id, error)
            })?;

        session.status = SessionStatus::Active;
        session.prompt = None;
        session.last_error = None;
        self.active_prompt_pane = None;
        self.input_buffer.clear();
        Ok(())
    }

    pub fn mark_inactive(&mut self, pane_id: u32, reason: impl Into<String>) {
        if let Some(session) = self.sessions.get_mut(&pane_id) {
            session.status = SessionStatus::Inactive;
            session.prompt = None;
            session.last_error = Some(reason.into());
        }
    }

    pub fn render_text(&self, cols: usize) -> String {
        let sessions = self.sessions.values().cloned().collect::<Vec<_>>();
        render_panel(&sessions, self.input_buffer.value(), &self.notices, cols)
    }

    pub fn snapshot(&self, zellij_session: &str) -> PanelSnapshot {
        PanelSnapshot {
            zellij_session: zellij_session.to_string(),
            sessions: self.sessions.values().cloned().collect(),
        }
    }

    pub fn replace_notice(&mut self, message: impl Into<String>) {
        self.notices.clear();
        self.notices.push(message.into());
    }

    pub fn save_snapshot(
        &self,
        path: impl AsRef<Path>,
        zellij_session: &str,
    ) -> Result<(), PersistenceError> {
        let snapshot = self.snapshot(zellij_session);
        save_snapshot(path.as_ref(), &snapshot)
    }

    pub fn resume_from_snapshot_path<D: CommandDispatcher>(
        &mut self,
        path: impl AsRef<Path>,
        dispatcher: &mut D,
    ) -> Result<(), ResumeError> {
        match load_snapshot(path.as_ref()) {
            Ok(snapshot) => {
                self.resume_from_snapshot(snapshot, dispatcher);
                Ok(())
            }
            Err(error) => {
                self.replace_notice(format!("snapshot error: {error}"));
                self.active_prompt_pane = None;
                self.input_buffer.clear();
                Err(ResumeError::Snapshot(error))
            }
        }
    }

    pub fn resume_from_snapshot<D: CommandDispatcher>(
        &mut self,
        snapshot: PanelSnapshot,
        dispatcher: &mut D,
    ) {
        self.resume_from_snapshot_inner(snapshot, dispatcher);
    }

    fn apply_hook_event(&mut self, event: HookEvent) {
        let session = self.sessions.entry(event.pane_id).or_insert_with(|| {
            SessionRecord::tracked(
                event.pane_id,
                event.workspace.clone(),
                event.cwd.clone(),
                event.agent.clone(),
                SessionStatus::Active,
                event.is_restorable,
                event.command.clone(),
            )
        });

        session.workspace = event.workspace;
        session.cwd = event.cwd;
        session.agent = event.agent;
        session.is_restorable = event.is_restorable;
        session.command = event.command;
        session.last_error = None;

        match event.event_kind {
            HookEventKind::NeedsInput => {
                session.status = SessionStatus::NeedsInput;
                session.prompt = event.prompt;
                self.active_prompt_pane = Some(session.pane_id);
            }
            HookEventKind::SessionStarted => {
                session.status = SessionStatus::Active;
                session.prompt = None;
            }
            HookEventKind::SessionEnded => {
                session.status = SessionStatus::Inactive;
                session.prompt = None;
            }
        }
    }

    fn resume_from_snapshot_inner<D: CommandDispatcher>(
        &mut self,
        snapshot: PanelSnapshot,
        dispatcher: &mut D,
    ) {
        let mut sessions = BTreeMap::new();
        let mut active_prompt_pane = None;
        self.notices.clear();

        for mut session in snapshot.sessions {
            if session.is_restorable {
                if let Some(command) = session.command.clone() {
                    let request = LaunchRequest {
                        pane_id_hint: Some(session.pane_id),
                        workspace: session.workspace.clone(),
                        cwd: session.cwd.clone(),
                        agent: session.agent.clone(),
                        command,
                    };
                    match dispatcher.open_command_pane(request) {
                        Ok(pane_id) => {
                            session.pane_id = pane_id;
                        }
                        Err(error) => {
                            session.status = SessionStatus::ResumeFailed;
                            session.prompt = None;
                            session.last_error = Some(error);
                        }
                    }
                }
            }

            if session.status == SessionStatus::NeedsInput && session.prompt.is_some() {
                active_prompt_pane = Some(session.pane_id);
            }
            sessions.insert(session.pane_id, session);
        }

        self.sessions = sessions;
        self.active_prompt_pane = active_prompt_pane;
        self.input_buffer.clear();
    }
}
