pub mod input;
pub mod integrations;
pub mod model;
pub mod persistence;
pub mod render;
pub mod state;

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::model::SessionRecord;
use crate::state::{CommandDispatcher, SubmitError};
use zellij_tile::prelude::BareKey;

pub struct State {
    panel: state::PanelController,
    snapshot_path: PathBuf,
    zellij_session: String,
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    permissions_granted: bool,
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    resume_requested: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            panel: state::PanelController::default(),
            snapshot_path: persistence::default_snapshot_path(),
            zellij_session: "default".to_string(),
            permissions_granted: false,
            resume_requested: false,
        }
    }
}

impl State {
    fn configure_snapshot(&mut self, configuration: &BTreeMap<String, String>) {
        self.snapshot_path = configuration
            .get("snapshot_path")
            .map(PathBuf::from)
            .unwrap_or_else(persistence::default_snapshot_path);
        self.zellij_session = configuration
            .get("zellij_session")
            .cloned()
            .unwrap_or_else(|| "default".to_string());
        self.resume_requested = false;
    }

    fn persist_snapshot(&mut self) {
        let _ = self
            .panel
            .save_snapshot(&self.snapshot_path, &self.zellij_session);
    }

    fn handle_key_internal<D: CommandDispatcher>(
        &mut self,
        key: BareKey,
        dispatcher: &mut D,
    ) -> bool {
        match key {
            BareKey::Enter => match self.panel.submit_answer(dispatcher) {
                Ok(()) => true,
                Err(SubmitError::MissingPrompt | SubmitError::StalePane(_)) => false,
                Err(SubmitError::Dispatch(_, _)) => true,
            },
            other => self.panel.handle_key(other),
        }
    }

    fn mark_pane_closed_internal(&mut self, pane_id: u32) -> bool {
        if self.panel.session(pane_id).is_none() {
            return false;
        }
        self.panel.mark_inactive(pane_id, "pane exited");
        true
    }

    fn pipe_payload_internal(&mut self, payload: &str) -> bool {
        self.panel.ingest_pipe_payload(payload).is_ok()
    }

    pub fn load_for_host<D: CommandDispatcher>(
        &mut self,
        configuration: &BTreeMap<String, String>,
        dispatcher: &mut D,
    ) {
        self.configure_snapshot(configuration);
        if self.snapshot_path.exists() {
            let _ = self
                .panel
                .resume_from_snapshot_path(&self.snapshot_path, dispatcher);
        }
    }

    pub fn handle_key_for_host<D: CommandDispatcher>(
        &mut self,
        key: BareKey,
        dispatcher: &mut D,
    ) -> bool {
        let changed = self.handle_key_internal(key, dispatcher);
        if changed && key == BareKey::Enter {
            self.persist_snapshot();
        }
        changed
    }

    pub fn mark_pane_closed_for_host(&mut self, pane_id: u32) -> bool {
        let changed = self.mark_pane_closed_internal(pane_id);
        if changed {
            self.persist_snapshot();
        }
        changed
    }

    pub fn pipe_payload_for_host(&mut self, payload: &str) -> bool {
        let changed = self.pipe_payload_internal(payload);
        if changed {
            self.persist_snapshot();
        }
        changed
    }

    pub fn render_text(&self, cols: usize) -> String {
        self.panel.render_text(cols)
    }

    pub fn session(&self, pane_id: u32) -> Option<&SessionRecord> {
        self.panel.session(pane_id)
    }
}

#[cfg(target_arch = "wasm32")]
mod plugin {
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    use zellij_tile::{prelude::*, register_plugin};

    use crate::State;
    use crate::model::{AgentKind, PanelSnapshot};
    use crate::state::{CommandDispatcher, LaunchRequest};

    const CONTEXT_OPERATION: &str = "operation";
    const LOAD_SNAPSHOT: &str = "load-snapshot";
    const SAVE_SNAPSHOT: &str = "save-snapshot";

    struct ZellijDispatcher;

    impl CommandDispatcher for ZellijDispatcher {
        fn write_chars_to_pane(&mut self, pane_id: u32, text: &str) -> Result<(), String> {
            write_chars_to_pane_id(text, PaneId::Terminal(pane_id));
            Ok(())
        }

        fn open_command_pane(&mut self, request: LaunchRequest) -> Result<u32, String> {
            let command = request
                .command
                .split_first()
                .ok_or_else(|| "missing command".to_string())?;
            let pane_id = open_command_pane(
                CommandToRun {
                    path: PathBuf::from(command.0),
                    args: command.1.to_vec(),
                    cwd: Some(request.cwd),
                },
                BTreeMap::from([
                    ("workspace".to_string(), request.workspace),
                    (
                        "agent".to_string(),
                        match request.agent {
                            AgentKind::Claude => "claude".to_string(),
                            AgentKind::Copilot => "copilot".to_string(),
                        },
                    ),
                ]),
            );
            match pane_id {
                Some(PaneId::Terminal(id)) => Ok(id),
                Some(other) => Err(format!("unexpected pane opened: {other:?}")),
                None => Err("zellij did not open a pane".to_string()),
            }
        }
    }

    fn command_context(operation: &str) -> BTreeMap<String, String> {
        BTreeMap::from([(CONTEXT_OPERATION.to_string(), operation.to_string())])
    }

    fn load_snapshot_from_host(snapshot_path: &PathBuf) {
        let path = snapshot_path.display().to_string();
        run_command(
            &[
                "sh",
                "-lc",
                "if [ -f \"$1\" ]; then cat \"$1\"; fi",
                "sh",
                path.as_str(),
            ],
            command_context(LOAD_SNAPSHOT),
        );
    }

    fn save_snapshot_to_host(snapshot_path: &PathBuf, snapshot_json: &str) {
        let path = snapshot_path.display().to_string();
        let mut env = BTreeMap::new();
        env.insert("SNAPSHOT_JSON".to_string(), snapshot_json.to_string());
        run_command_with_env_variables_and_cwd(
            &[
                "sh",
                "-lc",
                "mkdir -p \"$(dirname \"$1\")\" && printf '%s' \"$SNAPSHOT_JSON\" > \"$1\"",
                "sh",
                path.as_str(),
            ],
            env,
            PathBuf::from("."),
            command_context(SAVE_SNAPSHOT),
        );
    }

    fn decode_command_output(bytes: Vec<u8>) -> String {
        String::from_utf8_lossy(&bytes).trim().to_string()
    }

    impl State {
        fn request_resume(&mut self) {
            if !self.permissions_granted || self.resume_requested {
                return;
            }
            self.resume_requested = true;
            load_snapshot_from_host(&self.snapshot_path);
        }

        fn persist_snapshot_via_host_command(&mut self) {
            if !self.permissions_granted {
                return;
            }
            match serde_json::to_string_pretty(&self.panel.snapshot(&self.zellij_session)) {
                Ok(snapshot_json) => save_snapshot_to_host(&self.snapshot_path, &snapshot_json),
                Err(error) => self
                    .panel
                    .replace_notice(format!("snapshot error: {error}")),
            }
        }

        fn handle_command_result(
            &mut self,
            exit_code: Option<i32>,
            stdout: Vec<u8>,
            stderr: Vec<u8>,
            context: BTreeMap<String, String>,
        ) -> bool {
            match context.get(CONTEXT_OPERATION).map(String::as_str) {
                Some(LOAD_SNAPSHOT) => {
                    let stderr = decode_command_output(stderr);
                    if exit_code.unwrap_or(0) != 0 {
                        self.panel.replace_notice(format!(
                            "snapshot error: {}",
                            if stderr.is_empty() {
                                "failed to read snapshot".to_string()
                            } else {
                                stderr
                            }
                        ));
                        return true;
                    }
                    if stdout.is_empty() {
                        return false;
                    }
                    match serde_json::from_slice::<PanelSnapshot>(&stdout) {
                        Ok(snapshot) => {
                            self.panel
                                .resume_from_snapshot(snapshot, &mut ZellijDispatcher);
                            true
                        }
                        Err(error) => {
                            self.panel
                                .replace_notice(format!("snapshot error: {error}"));
                            true
                        }
                    }
                }
                Some(SAVE_SNAPSHOT) => {
                    if exit_code.unwrap_or(0) != 0 {
                        let stderr = decode_command_output(stderr);
                        self.panel.replace_notice(format!(
                            "snapshot error: {}",
                            if stderr.is_empty() {
                                "failed to save snapshot".to_string()
                            } else {
                                stderr
                            }
                        ));
                        return true;
                    }
                    false
                }
                _ => false,
            }
        }
    }

    impl ZellijPlugin for State {
        fn load(&mut self, configuration: BTreeMap<String, String>) {
            self.configure_snapshot(&configuration);
            subscribe(&[
                EventType::Key,
                EventType::PaneClosed,
                EventType::PermissionRequestResult,
                EventType::RunCommandResult,
            ]);
            request_permission(&[
                PermissionType::ReadApplicationState,
                PermissionType::ChangeApplicationState,
                PermissionType::RunCommands,
                PermissionType::WriteToStdin,
                PermissionType::ReadCliPipes,
                PermissionType::OpenTerminalsOrPlugins,
                PermissionType::ReadPaneContents,
            ]);
            set_selectable(true);
        }

        fn update(&mut self, event: Event) -> bool {
            match event {
                Event::PermissionRequestResult(PermissionStatus::Granted) => {
                    self.permissions_granted = true;
                    self.request_resume();
                    false
                }
                Event::PermissionRequestResult(PermissionStatus::Denied) => {
                    self.permissions_granted = false;
                    self.panel
                        .replace_notice("snapshot error: plugin permissions denied");
                    true
                }
                Event::RunCommandResult(exit_code, stdout, stderr, context) => {
                    self.handle_command_result(exit_code, stdout, stderr, context)
                }
                Event::Key(key) => {
                    let changed = self.handle_key_internal(key.bare_key, &mut ZellijDispatcher);
                    if changed && key.bare_key == BareKey::Enter {
                        self.persist_snapshot_via_host_command();
                    }
                    changed
                }
                Event::PaneClosed(PaneId::Terminal(pane_id)) => {
                    let changed = self.mark_pane_closed_internal(pane_id);
                    if changed {
                        self.persist_snapshot_via_host_command();
                    }
                    changed
                }
                _ => false,
            }
        }

        fn pipe(&mut self, pipe_message: PipeMessage) -> bool {
            if let Some(payload) = pipe_message.payload {
                let changed = self.pipe_payload_internal(&payload);
                if changed {
                    self.persist_snapshot_via_host_command();
                }
                changed
            } else {
                false
            }
        }

        fn render(&mut self, _rows: usize, cols: usize) {
            print!("{}", self.render_text(cols));
        }
    }

    register_plugin!(State);
}
