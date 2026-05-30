use serde_json::Value;
use thiserror::Error;

use crate::model::HookEvent;

pub mod claude;
pub mod copilot;

#[derive(Debug, Error)]
pub enum HookPayloadError {
    #[error("hook payload is not valid JSON: {0}")]
    InvalidJson(#[from] serde_json::Error),
    #[error("hook payload missing string field `{0}`")]
    MissingString(&'static str),
    #[error("hook payload missing u32 field `{0}`")]
    MissingU32(&'static str),
    #[error("hook payload missing string-array field `{0}`")]
    MissingStringArray(&'static str),
    #[error("hook payload has unsupported source `{0}`")]
    UnsupportedSource(String),
    #[error("hook payload has unsupported event `{0}`")]
    UnsupportedEvent(String),
}

pub fn normalize_hook_payload(payload: &str) -> Result<HookEvent, HookPayloadError> {
    let value: Value = serde_json::from_str(payload)?;
    let source = string_field(&value, &["source", "provider"])?;
    match source.as_str() {
        "claude" => claude::normalize(&value),
        "copilot" => copilot::normalize(&value),
        other => Err(HookPayloadError::UnsupportedSource(other.to_string())),
    }
}

pub(crate) fn string_field(
    value: &Value,
    names: &[&'static str],
) -> Result<String, HookPayloadError> {
    names
        .iter()
        .find_map(|name| {
            value
                .get(*name)
                .and_then(Value::as_str)
                .map(ToOwned::to_owned)
        })
        .ok_or(HookPayloadError::MissingString(names[0]))
}

pub(crate) fn optional_string_field(value: &Value, names: &[&'static str]) -> Option<String> {
    names.iter().find_map(|name| {
        value
            .get(*name)
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
    })
}

pub(crate) fn u32_field(value: &Value, names: &[&'static str]) -> Result<u32, HookPayloadError> {
    names
        .iter()
        .find_map(|name| {
            value
                .get(*name)
                .and_then(Value::as_u64)
                .map(|raw| raw as u32)
        })
        .ok_or(HookPayloadError::MissingU32(names[0]))
}

pub(crate) fn optional_bool_field(value: &Value, names: &[&'static str]) -> Option<bool> {
    names
        .iter()
        .find_map(|name| value.get(*name).and_then(Value::as_bool))
}

pub(crate) fn optional_string_array_field(
    value: &Value,
    names: &[&'static str],
) -> Option<Vec<String>> {
    names.iter().find_map(|name| {
        value.get(*name).and_then(Value::as_array).map(|values| {
            values
                .iter()
                .filter_map(Value::as_str)
                .map(ToOwned::to_owned)
                .collect::<Vec<_>>()
        })
    })
}

pub(crate) fn normalize_event_name(event_name: &str) -> String {
    event_name
        .chars()
        .enumerate()
        .flat_map(|(index, character)| match character {
            'A'..='Z' if index == 0 => vec![character.to_ascii_lowercase()],
            'A'..='Z' => vec!['-', character.to_ascii_lowercase()],
            '_' => vec!['-'],
            other => vec![other.to_ascii_lowercase()],
        })
        .collect::<String>()
        .trim_start_matches('-')
        .to_string()
}
