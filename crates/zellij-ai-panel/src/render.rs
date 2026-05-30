use crate::model::SessionRecord;

pub fn render_panel(
    sessions: &[SessionRecord],
    input_buffer: &str,
    notices: &[String],
    cols: usize,
) -> String {
    if cols == 0 {
        return String::new();
    }

    let mut lines = vec![
        "zellij-ai-panel".to_string(),
        "Pane | Workspace | Cwd | Agent | Status | Restore | Prompt".to_string(),
    ];

    for session in sessions {
        let prompt = session
            .prompt
            .as_ref()
            .map(|prompt| prompt.prompt.as_str())
            .unwrap_or("-");
        lines.push(format!(
            "{} | {} | {} | {} | {} | {} | {}",
            session.pane_id,
            session.workspace,
            session.cwd.display(),
            session.agent,
            session.status,
            if session.is_restorable { "yes" } else { "no" },
            prompt,
        ));
        if let Some(error) = &session.last_error {
            lines.push(format!("  error: {error}"));
        }
    }

    for notice in notices {
        lines.push(format!("Notice: {notice}"));
    }
    lines.push(format!("Answer: {input_buffer}"));
    lines
        .into_iter()
        .map(|line| line.chars().take(cols).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}
