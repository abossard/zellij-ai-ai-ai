use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use zellij_ai_panel::{
    State,
    model::{AgentKind, PanelSnapshot, SessionRecord, SessionStatus},
    persistence::{load_snapshot, save_snapshot, snapshot_path},
    state::{CommandDispatcher, LaunchRequest, PanelController},
};
use zellij_tile::prelude::BareKey;

const CLAUDE_USER_INPUT: &str = include_str!("fixtures/claude-user-input.json");
const COPILOT_PERMISSION_REQUEST: &str = include_str!("fixtures/copilot-permission-request.json");
const COPILOT_NOTIFICATION_VSCODE: &str = include_str!("fixtures/copilot-notification-vscode.json");
const COPILOT_SESSION_STARTED: &str = include_str!("fixtures/copilot-session-started.json");
const COPILOT_SESSION_ENDED: &str = include_str!("fixtures/copilot-session-ended.json");
const MALFORMED_HOOK: &str = include_str!("fixtures/malformed-hook.json");
const RESUME_SNAPSHOT: &str = include_str!("fixtures/resume-snapshot.json");
const CORRUPT_SNAPSHOT: &str = include_str!("fixtures/corrupt-snapshot.json");

fn write_fixture(relative_name: &str, contents: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/test-artifacts");
    fs::create_dir_all(&root).unwrap();
    let path = root.join(relative_name);
    fs::write(&path, contents).unwrap();
    path
}

fn hook_script_path(relative_name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative_name)
}

#[derive(Default)]
struct FakeDispatcher {
    writes: Vec<(u32, String)>,
    launches: Vec<LaunchRequest>,
    launch_results: Vec<Result<u32, String>>,
}

impl CommandDispatcher for FakeDispatcher {
    fn write_chars_to_pane(&mut self, pane_id: u32, text: &str) -> Result<(), String> {
        self.writes.push((pane_id, text.to_string()));
        Ok(())
    }

    fn open_command_pane(&mut self, request: LaunchRequest) -> Result<u32, String> {
        self.launches.push(request);
        self.launch_results.pop().unwrap_or_else(|| {
            Ok(self
                .launches
                .last()
                .unwrap()
                .pane_id_hint
                .unwrap_or_default())
        })
    }
}

#[test]
fn render_lists_every_tracked_session_with_required_columns() {
    let panel = PanelController::from_sessions(vec![
        SessionRecord::tracked(
            7,
            "main",
            PathBuf::from("/worktrees/repo-a"),
            AgentKind::Claude,
            SessionStatus::Active,
            true,
            Some(vec!["claude".into(), "code".into()]),
        ),
        SessionRecord::tracked(
            12,
            "ops",
            PathBuf::from("/worktrees/repo-b"),
            AgentKind::Copilot,
            SessionStatus::NeedsInput,
            false,
            Some(vec!["gh".into(), "copilot".into(), "chat".into()]),
        ),
    ]);

    let rendered = panel.render_text(120);

    assert!(
        rendered.contains("Pane | Workspace | Cwd | Agent | Status | Restore"),
        "{rendered}"
    );
    assert!(
        rendered.contains("7 | main | /worktrees/repo-a | claude | active | yes"),
        "{rendered}"
    );
    assert!(
        rendered.contains("12 | ops | /worktrees/repo-b | copilot | needs-input | no"),
        "{rendered}"
    );
    assert_eq!(
        rendered.matches("/worktrees/repo-a").count(),
        1,
        "{rendered}"
    );
    assert_eq!(
        rendered.matches("/worktrees/repo-b").count(),
        1,
        "{rendered}"
    );
}

#[test]
fn render_truncates_lines_to_requested_width() {
    let panel = PanelController::from_sessions(vec![SessionRecord::tracked(
        7,
        "main",
        PathBuf::from("/worktrees/repo-a/with/a/path/that/should/not/fit"),
        AgentKind::Claude,
        SessionStatus::Active,
        true,
        Some(vec!["claude".into(), "code".into()]),
    )]);

    let rendered = panel.render_text(32);

    assert!(
        rendered.lines().all(|line| line.chars().count() <= 32),
        "{rendered}"
    );
    assert!(
        !rendered.contains("/worktrees/repo-a/with/a/path/that/should/not/fit"),
        "{rendered}"
    );
}

#[test]
fn pipe_payloads_from_supported_hooks_mark_sessions_needing_input() {
    let cases = [
        (CLAUDE_USER_INPUT, 41, "Approve migration?"),
        (COPILOT_PERMISSION_REQUEST, 52, "Allow gh api access?"),
        (
            COPILOT_NOTIFICATION_VSCODE,
            53,
            "Need your approval to continue",
        ),
    ];

    for (payload, pane_id, prompt) in cases {
        let mut panel = PanelController::default();
        panel.ingest_pipe_payload(payload).unwrap();

        let rendered = panel.render_text(120);
        assert!(rendered.contains(prompt), "{rendered}");
        assert!(rendered.contains(&format!("{pane_id} |")), "{rendered}");
        assert_eq!(
            panel.session(pane_id).unwrap().status,
            SessionStatus::NeedsInput
        );
    }
}

#[test]
fn uppercase_event_names_drive_session_lifecycle_updates() {
    let mut panel = PanelController::default();

    panel.ingest_pipe_payload(COPILOT_SESSION_STARTED).unwrap();
    let started = panel.session(77).unwrap();
    assert_eq!(started.status, SessionStatus::Active);
    assert!(started.prompt.is_none());

    panel
        .ingest_pipe_payload(COPILOT_PERMISSION_REQUEST)
        .unwrap();
    assert_eq!(panel.session(52).unwrap().status, SessionStatus::NeedsInput);
    panel.ingest_pipe_payload(COPILOT_SESSION_ENDED).unwrap();

    let ended = panel.session(52).unwrap();
    assert_eq!(ended.status, SessionStatus::Inactive);
    assert!(ended.prompt.is_none());
}

#[test]
fn malformed_hook_payload_is_rejected() {
    let mut panel = PanelController::default();

    let error = panel.ingest_pipe_payload(MALFORMED_HOOK).unwrap_err();

    assert!(error.to_string().contains("hook payload"), "{error}");
}

#[test]
fn snapshots_round_trip_through_persistence_format() {
    let snapshot = PanelSnapshot {
        zellij_session: "workspace-main".to_string(),
        sessions: vec![SessionRecord::tracked(
            7,
            "main",
            PathBuf::from("/repo/claude"),
            AgentKind::Claude,
            SessionStatus::Active,
            true,
            Some(vec!["claude".to_string(), "code".to_string()]),
        )],
    };
    let config_root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("target/test-artifacts/config-root");
    let path = snapshot_path(&config_root);

    save_snapshot(&path, &snapshot).unwrap();
    let loaded = load_snapshot(&path).unwrap();

    assert_eq!(loaded, snapshot);
    assert!(path.ends_with("snapshot.json"), "{}", path.display());
}

#[test]
fn state_loads_snapshots_and_persists_follow_up_state_changes() {
    let snapshot_path = write_fixture("state-boundary-snapshot.json", RESUME_SNAPSHOT);
    let configuration = BTreeMap::from([
        (
            "snapshot_path".to_string(),
            snapshot_path.display().to_string(),
        ),
        ("zellij_session".to_string(), "workspace-main".to_string()),
    ]);
    let mut state = State::default();
    let mut dispatcher = FakeDispatcher::default();

    state.load_for_host(&configuration, &mut dispatcher);

    assert_eq!(dispatcher.launches.len(), 1);
    assert!(
        state
            .render_text(120)
            .contains("90 | main | /repo/claude | claude | active | yes")
    );

    assert!(state.pipe_payload_for_host(CLAUDE_USER_INPUT));
    let after_prompt = load_snapshot(&snapshot_path).unwrap();
    let prompted = after_prompt
        .sessions
        .iter()
        .find(|session| session.pane_id == 41)
        .unwrap();
    assert_eq!(prompted.status, SessionStatus::NeedsInput);
    assert_eq!(after_prompt.zellij_session, "workspace-main");

    state.handle_key_for_host(BareKey::Char('y'), &mut dispatcher);
    state.handle_key_for_host(BareKey::Char('e'), &mut dispatcher);
    state.handle_key_for_host(BareKey::Char('s'), &mut dispatcher);
    assert!(state.handle_key_for_host(BareKey::Enter, &mut dispatcher));
    let after_answer = load_snapshot(&snapshot_path).unwrap();
    let answered = after_answer
        .sessions
        .iter()
        .find(|session| session.pane_id == 41)
        .unwrap();
    assert_eq!(answered.status, SessionStatus::Active);
    assert!(answered.prompt.is_none());
    assert_eq!(dispatcher.writes.last(), Some(&(41, "yes\n".to_string())));

    assert!(state.mark_pane_closed_for_host(41));
    let after_close = load_snapshot(&snapshot_path).unwrap();
    let closed = after_close
        .sessions
        .iter()
        .find(|session| session.pane_id == 41)
        .unwrap();
    assert_eq!(closed.status, SessionStatus::Inactive);
    assert_eq!(closed.last_error.as_deref(), Some("pane exited"));
}

#[test]
fn submitting_answer_writes_exact_response_and_clears_prompt() {
    let mut panel = PanelController::default();
    panel.ingest_pipe_payload(CLAUDE_USER_INPUT).unwrap();
    panel.handle_key(BareKey::Char('y'));
    panel.handle_key(BareKey::Char('e'));
    panel.handle_key(BareKey::Char('x'));
    panel.handle_key(BareKey::Backspace);
    panel.handle_key(BareKey::Char('s'));

    let mut dispatcher = FakeDispatcher::default();
    panel.submit_answer(&mut dispatcher).unwrap();

    assert_eq!(dispatcher.writes, vec![(41, "yes\n".to_string())]);
    let session = panel.session(41).unwrap();
    assert_eq!(session.status, SessionStatus::Active);
    assert!(session.prompt.is_none());
    assert!(!panel.render_text(120).contains("Approve migration?"));
}

#[test]
fn resume_reloads_snapshots_and_relaunches_only_restorable_commands() {
    let snapshot_path = write_fixture("resume-snapshot.json", RESUME_SNAPSHOT);
    let mut panel = PanelController::default();
    let mut dispatcher = FakeDispatcher::default();

    panel
        .resume_from_snapshot_path(&snapshot_path, &mut dispatcher)
        .unwrap();

    assert_eq!(dispatcher.launches.len(), 1);
    assert_eq!(dispatcher.launches[0].pane_id_hint, Some(90));
    assert_eq!(dispatcher.launches[0].cwd, PathBuf::from("/repo/claude"));
    assert_eq!(
        dispatcher.launches[0].command,
        vec!["claude".to_string(), "code".to_string()]
    );

    let rendered = panel.render_text(120);
    assert!(
        rendered.contains("90 | main | /repo/claude | claude | active | yes"),
        "{rendered}"
    );
    assert!(
        rendered.contains("91 | docs | /repo/docs | copilot | inactive | no"),
        "{rendered}"
    );
}

#[test]
fn hook_scripts_require_zellij_pane_id() {
    let cases = [
        (
            "hooks/claude/forward_to_zellij.sh",
            "claude-hook.json",
            CLAUDE_USER_INPUT,
        ),
        (
            "hooks/copilot/forward_to_zellij.sh",
            "copilot-hook.json",
            COPILOT_PERMISSION_REQUEST,
        ),
    ];

    for (script, fixture_name, payload) in cases {
        let payload_path = write_fixture(fixture_name, payload);

        let success = Command::new("bash")
            .arg(hook_script_path(script))
            .arg(&payload_path)
            .env("ZELLIJ_AI_ECHO_ONLY", "1")
            .env("ZELLIJ_PANE_ID", "41")
            .output()
            .unwrap();
        assert!(
            success.status.success(),
            "{}",
            String::from_utf8_lossy(&success.stderr)
        );
        assert!(String::from_utf8_lossy(&success.stdout).contains("\"pane_id\":41"));

        let failure = Command::new("bash")
            .arg(hook_script_path(script))
            .arg(&payload_path)
            .env("ZELLIJ_AI_ECHO_ONLY", "1")
            .env_remove("ZELLIJ_PANE_ID")
            .output()
            .unwrap();
        assert!(!failure.status.success());
        assert!(String::from_utf8_lossy(&failure.stderr).contains("ZELLIJ_PANE_ID"));
    }
}

#[test]
fn stale_panes_failed_relaunches_and_corrupt_snapshots_surface_failure_state_without_writes() {
    let mut stale_panel = PanelController::default();
    stale_panel.ingest_pipe_payload(CLAUDE_USER_INPUT).unwrap();
    stale_panel.mark_inactive(41, "pane exited");
    stale_panel.handle_key(BareKey::Char('n'));
    stale_panel.handle_key(BareKey::Char('o'));

    let mut stale_dispatcher = FakeDispatcher::default();
    let stale_error = stale_panel
        .submit_answer(&mut stale_dispatcher)
        .unwrap_err();
    assert!(stale_error.to_string().contains("stale"), "{stale_error}");
    assert!(stale_dispatcher.writes.is_empty());
    assert_eq!(
        stale_panel.session(41).unwrap().status,
        SessionStatus::Inactive
    );

    let resume_path = write_fixture("resume-failed.json", RESUME_SNAPSHOT);
    let mut failed_panel = PanelController::default();
    let mut failed_dispatcher = FakeDispatcher {
        launch_results: vec![Err("relaunch failed".to_string())],
        ..FakeDispatcher::default()
    };

    failed_panel
        .resume_from_snapshot_path(&resume_path, &mut failed_dispatcher)
        .unwrap();

    let failed_session = failed_panel.session(90).unwrap();
    assert_eq!(failed_session.status, SessionStatus::ResumeFailed);
    assert!(failed_session.prompt.is_none());
    let failed_render = failed_panel.render_text(120);
    assert!(failed_render.contains("resume-failed"), "{failed_render}");
    assert!(failed_render.contains("relaunch failed"), "{failed_render}");

    let corrupt_path = write_fixture("corrupt-snapshot.json", CORRUPT_SNAPSHOT);
    let mut corrupt_panel = PanelController::default();
    let corrupt_error = corrupt_panel
        .resume_from_snapshot_path(&corrupt_path, &mut FakeDispatcher::default())
        .unwrap_err();
    assert!(
        corrupt_error.to_string().contains("snapshot"),
        "{corrupt_error}"
    );
    assert!(corrupt_panel.render_text(120).contains("snapshot error"));
}
