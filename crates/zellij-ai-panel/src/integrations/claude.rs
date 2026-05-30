use std::path::PathBuf;

use serde_json::Value;

use crate::model::{AgentKind, HookEvent, HookEventKind, PendingPrompt};

use super::{
    HookPayloadError, normalize_event_name, optional_bool_field, optional_string_array_field,
    optional_string_field, string_field, u32_field,
};

pub fn normalize(value: &Value) -> Result<HookEvent, HookPayloadError> {
    let event_name = normalize_event_name(&string_field(
        value,
        &["event", "event_name", "hook_event_name"],
    )?);
    let prompt = optional_string_field(value, &["prompt", "question", "message"]);
    let event_kind = match event_name.as_str() {
        "user-input-required" | "permission-request" | "notification" => HookEventKind::NeedsInput,
        "session-start" | "start" => HookEventKind::SessionStarted,
        "session-end" | "stop" => HookEventKind::SessionEnded,
        other => return Err(HookPayloadError::UnsupportedEvent(other.to_string())),
    };

    Ok(HookEvent {
        pane_id: u32_field(value, &["pane_id", "paneId"])?,
        workspace: string_field(value, &["workspace"])?,
        cwd: PathBuf::from(string_field(value, &["cwd"])?),
        agent: AgentKind::Claude,
        event_kind,
        prompt: prompt.map(|prompt| PendingPrompt {
            prompt,
            submit_key: "\n".to_string(),
        }),
        is_restorable: optional_bool_field(value, &["restorable"]).unwrap_or(true),
        command: optional_string_array_field(value, &["command", "argv"]),
    })
}
