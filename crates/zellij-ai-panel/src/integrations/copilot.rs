use std::path::PathBuf;

use serde_json::Value;

use crate::model::{AgentKind, HookEvent, HookEventKind, PendingPrompt};

use super::{
    HookPayloadError, normalize_event_name, optional_bool_field, optional_string_array_field,
    optional_string_field, string_field, u32_field,
};

pub fn normalize(value: &Value) -> Result<HookEvent, HookPayloadError> {
    let event_name =
        normalize_event_name(&string_field(value, &["eventName", "event_name", "event"])?);
    let prompt = optional_string_field(value, &["question", "prompt", "message"]);
    let event_kind = match event_name.as_str() {
        "user-input-required" | "permission-request" | "notification" => HookEventKind::NeedsInput,
        "session-start" | "session-started" | "start" => HookEventKind::SessionStarted,
        "session-end" | "agent-stop" | "session-ended" | "stop" => HookEventKind::SessionEnded,
        other => return Err(HookPayloadError::UnsupportedEvent(other.to_string())),
    };

    Ok(HookEvent {
        pane_id: u32_field(value, &["paneId", "pane_id"])?,
        workspace: string_field(value, &["workspace"])?,
        cwd: PathBuf::from(string_field(value, &["cwd"])?),
        agent: AgentKind::Copilot,
        event_kind,
        prompt: prompt.map(|prompt| PendingPrompt {
            prompt,
            submit_key: "\n".to_string(),
        }),
        is_restorable: optional_bool_field(value, &["restorable"]).unwrap_or(true),
        command: optional_string_array_field(value, &["command", "argv"]),
    })
}
