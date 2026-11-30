use std::sync::Arc;

use {
    moltis_agents::model::ReasoningEffort,
    moltis_channels::{Error as ChannelError, Result as ChannelResult},
    moltis_providers::model_id::model_id_with_reasoning,
    moltis_sessions::metadata::SqliteSessionMetadata,
};

use crate::{
    broadcast::{BroadcastOpts, broadcast},
    state::GatewayState,
};

/// Parse `/reasoning` args.
///
/// `Ok(None)` means report the current level. `Ok(Some(None))` clears the
/// override. `Ok(Some(Some(effort)))` stores that level.
pub(in crate::channel_events) fn parse_reasoning_command(
    args: &str,
) -> Result<Option<Option<ReasoningEffort>>, String> {
    let normalized = args.trim().to_ascii_lowercase();
    if normalized.is_empty() {
        return Ok(None);
    }
    if matches!(normalized.as_str(), "default" | "reset" | "clear") {
        return Ok(Some(None));
    }
    ReasoningEffort::try_from(normalized.as_str())
        .map(|effort| Some(Some(effort)))
        .map_err(|_| "usage: /reasoning [low|medium|high|default]".to_string())
}

pub(in crate::channel_events) fn reasoning_status_line(
    stored: Option<&str>,
    model_id: Option<&str>,
) -> String {
    if let Some(stored) = stored.map(str::trim).filter(|value| !value.is_empty()) {
        return format!("Reasoning is {stored} for this chat.");
    }
    if model_id
        .is_some_and(|id| moltis_providers::model_id::implicit_reasoning_effort(id).is_some())
    {
        return "Reasoning is medium (default) for this chat.".to_string();
    }
    "Reasoning is off for this chat. Use /reasoning low, medium, or high.".to_string()
}

pub(in crate::channel_events) fn reasoning_set_line(effort: &str) -> String {
    if matches!(effort, "high" | "xhigh" | "max") {
        format!(
            "Reasoning set to {effort} for this chat. It stays until you change it. This is the slow path."
        )
    } else {
        format!("Reasoning set to {effort} for this chat. It stays until you change it.")
    }
}

/// Apply a stored per-chat effort on top of the model id a channel pin resends.
#[must_use]
pub(in crate::channel_events) fn channel_model_with_session_effort(
    channel_model: &str,
    stored_effort: Option<&str>,
) -> String {
    model_id_with_reasoning(channel_model, stored_effort)
}

pub(in crate::channel_events) async fn handle_reasoning(
    state: &Arc<GatewayState>,
    session_metadata: &SqliteSessionMetadata,
    session_key: &str,
    args: &str,
) -> ChannelResult<String> {
    let parsed = parse_reasoning_command(args).map_err(ChannelError::invalid_input)?;
    let entry = session_metadata.get(session_key).await;
    match parsed {
        None => Ok(reasoning_status_line(
            entry
                .as_ref()
                .and_then(|entry| entry.reasoning_effort.as_deref()),
            entry.as_ref().and_then(|entry| entry.model.as_deref()),
        )),
        Some(effort) => {
            session_metadata
                .upsert(session_key, None)
                .await
                .map_err(|e| ChannelError::external("saving reasoning effort", e))?;
            session_metadata
                .set_reasoning_effort(session_key, effort.map(ReasoningEffort::as_str))
                .await
                .map_err(|e| ChannelError::external("saving reasoning effort", e))?;
            broadcast(
                state,
                "session",
                serde_json::json!({
                    "kind": "patched",
                    "sessionKey": session_key,
                }),
                BroadcastOpts {
                    drop_if_slow: true,
                    ..Default::default()
                },
            )
            .await;
            match effort {
                Some(effort) => Ok(reasoning_set_line(effort.as_str())),
                None => Ok(
                    "Reasoning override cleared for this chat. Qwen stays on medium.".to_string(),
                ),
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use {
        super::{
            channel_model_with_session_effort, parse_reasoning_command, reasoning_set_line,
            reasoning_status_line,
        },
        moltis_agents::model::ReasoningEffort,
    };

    #[test]
    fn bare_command_reports_status_and_high_is_stored() {
        assert_eq!(parse_reasoning_command("").unwrap(), None);
        assert_eq!(parse_reasoning_command("   ").unwrap(), None);
        assert_eq!(
            parse_reasoning_command("high").unwrap(),
            Some(Some(ReasoningEffort::High))
        );
        assert_eq!(
            parse_reasoning_command("MEDIUM").unwrap(),
            Some(Some(ReasoningEffort::Medium))
        );
        assert_eq!(parse_reasoning_command("default").unwrap(), Some(None));
        assert!(parse_reasoning_command("turbo").is_err());
    }

    #[test]
    fn status_uses_the_topic_override_then_the_qwen_default() {
        assert_eq!(
            reasoning_status_line(Some("high"), Some("qwen3.8-flash-next")),
            "Reasoning is high for this chat."
        );
        assert_eq!(
            reasoning_status_line(None, Some("custom-spark::qwen3.8-flash-next")),
            "Reasoning is medium (default) for this chat."
        );
        assert_eq!(
            reasoning_status_line(None, Some("grok-4.7")),
            "Reasoning is off for this chat. Use /reasoning low, medium, or high."
        );
    }

    #[test]
    fn channel_pin_keeps_the_topic_effort() {
        assert_eq!(
            channel_model_with_session_effort("qwen3.8-flash-next", Some("high")),
            "qwen3.8-flash-next@reasoning-high"
        );
        assert_eq!(
            channel_model_with_session_effort("qwen3.8-flash-next", None),
            "qwen3.8-flash-next"
        );
        assert!(reasoning_set_line("high").contains("slow path"));
        assert!(!reasoning_set_line("medium").contains("slow path"));
    }
}
