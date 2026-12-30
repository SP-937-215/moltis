//! Model ID manipulation: namespacing, reasoning suffix parsing, raw ID extraction.

/// Separator between provider namespace and model ID.
pub(crate) const MODEL_ID_NAMESPACE_SEP: &str = "::";

/// Separator between a model ID and its reasoning effort suffix.
pub(crate) const REASONING_SUFFIX_SEP: char = '@';

/// Reasoning effort suffixes appended to model IDs.
///
/// Derived from [`ReasoningEffort::ALL`] — one entry per level.
pub(crate) const REASONING_SUFFIXES: &[(&str, moltis_agents::model::ReasoningEffort)] = &[
    (
        "reasoning-minimal",
        moltis_agents::model::ReasoningEffort::Minimal,
    ),
    ("reasoning-low", moltis_agents::model::ReasoningEffort::Low),
    (
        "reasoning-medium",
        moltis_agents::model::ReasoningEffort::Medium,
    ),
    (
        "reasoning-high",
        moltis_agents::model::ReasoningEffort::High,
    ),
    (
        "reasoning-xhigh",
        moltis_agents::model::ReasoningEffort::ExtraHigh,
    ),
    ("reasoning-max", moltis_agents::model::ReasoningEffort::Max),
];

#[must_use]
pub fn namespaced_model_id(provider: &str, model_id: &str) -> String {
    if model_id.contains(MODEL_ID_NAMESPACE_SEP) {
        return model_id.to_string();
    }
    format!("{provider}{MODEL_ID_NAMESPACE_SEP}{model_id}")
}

/// Split a model ID into (base_id, optional reasoning effort).
///
/// Examples:
/// - `"anthropic::claude-opus-4-5@reasoning-high"` → `("anthropic::claude-opus-4-5", Some(High))`
/// - `"gpt-4o"` → `("gpt-4o", None)`
#[must_use]
pub fn split_reasoning_suffix(
    model_id: &str,
) -> (&str, Option<moltis_agents::model::ReasoningEffort>) {
    if let Some((base, suffix)) = model_id.rsplit_once(REASONING_SUFFIX_SEP) {
        for &(tag, effort) in REASONING_SUFFIXES {
            if suffix == tag {
                return (base, Some(effort));
            }
        }
    }
    (model_id, None)
}

#[must_use]
pub fn raw_model_id(model_id: &str) -> &str {
    // Fast path: skip reasoning suffix parsing when no `@` is present.
    let base = if model_id.contains(REASONING_SUFFIX_SEP) {
        split_reasoning_suffix(model_id).0
    } else {
        model_id
    };
    base.rsplit_once(MODEL_ID_NAMESPACE_SEP)
        .map(|(_, raw)| raw)
        .unwrap_or(base)
}

#[must_use]
pub(crate) fn capability_model_id(model_id: &str) -> &str {
    let raw = raw_model_id(model_id).trim();
    raw.rsplit('/')
        .next()
        .filter(|id| !id.is_empty())
        .unwrap_or(raw)
}

pub(crate) fn configured_model_for_provider(model_id: &str) -> &str {
    raw_model_id(model_id)
}

/// Effort to send when the caller did not set one.
///
/// Spark's Qwen3.8 Flash Next chat template treats a missing
/// `reasoning_effort` as xhigh. Muse Glimmer 1.5 also defaults to xhigh on
/// the server. Send medium for both unless the caller already chose a level.
/// An explicit suffix is left alone so a session override still wins.
#[must_use]
pub fn implicit_reasoning_effort(model_id: &str) -> Option<moltis_agents::model::ReasoningEffort> {
    if split_reasoning_suffix(model_id).1.is_some() {
        return None;
    }
    let id = capability_model_id(model_id);
    if id == "qwen3.8-flash-next" || id.starts_with("muse-glimmer") {
        Some(moltis_agents::model::ReasoningEffort::Medium)
    } else {
        None
    }
}

/// Append a session reasoning override to a channel-pinned model id.
///
/// The channel pin is resent on every message without a suffix. The stored
/// effort is the wire name (`high`), not the `@reasoning-high` tag.
#[must_use]
pub fn model_id_with_reasoning(model_id: &str, effort: Option<&str>) -> String {
    let (base, _) = split_reasoning_suffix(model_id);
    match effort.map(str::trim).filter(|effort| !effort.is_empty()) {
        Some(effort) => format!("{base}@reasoning-{effort}"),
        None => base.to_string(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn split_reasoning_suffix_parses_effort_levels() {
        use moltis_agents::model::ReasoningEffort;
        assert_eq!(
            split_reasoning_suffix("anthropic::claude-opus-4-5@reasoning-high"),
            ("anthropic::claude-opus-4-5", Some(ReasoningEffort::High))
        );
        assert_eq!(
            split_reasoning_suffix("o3@reasoning-low"),
            ("o3", Some(ReasoningEffort::Low))
        );
        assert_eq!(
            split_reasoning_suffix("model@reasoning-minimal"),
            ("model", Some(ReasoningEffort::Minimal))
        );
        assert_eq!(
            split_reasoning_suffix("gpt-5@reasoning-xhigh"),
            ("gpt-5", Some(ReasoningEffort::ExtraHigh))
        );
        assert_eq!(
            split_reasoning_suffix("gpt-5.6-sol@reasoning-max"),
            ("gpt-5.6-sol", Some(ReasoningEffort::Max))
        );
        assert_eq!(split_reasoning_suffix("gpt-4o"), ("gpt-4o", None));
        assert_eq!(
            split_reasoning_suffix("model@unknown-suffix"),
            ("model@unknown-suffix", None)
        );
    }

    #[test]
    fn reasoning_suffixes_covers_all_efforts() {
        use moltis_agents::model::ReasoningEffort;
        for effort in ReasoningEffort::ALL {
            assert!(
                REASONING_SUFFIXES.iter().any(|(_, e)| e == effort),
                "REASONING_SUFFIXES missing entry for {:?}",
                effort
            );
        }
    }

    #[test]
    fn qwen_flash_next_defaults_to_medium_unless_the_caller_set_an_effort() {
        use moltis_agents::model::ReasoningEffort;
        assert_eq!(
            implicit_reasoning_effort("qwen3.8-flash-next"),
            Some(ReasoningEffort::Medium)
        );
        assert_eq!(
            implicit_reasoning_effort("custom-spark::qwen3.8-flash-next"),
            Some(ReasoningEffort::Medium)
        );
        assert_eq!(
            implicit_reasoning_effort("qwen3.8-flash-next@reasoning-high"),
            None
        );
        assert_eq!(implicit_reasoning_effort("gpt-4o"), None);
        assert_eq!(implicit_reasoning_effort("grok-4.7"), None);
    }

    #[test]
    fn muse_glimmer_defaults_to_medium_unless_the_caller_set_an_effort() {
        use moltis_agents::model::ReasoningEffort;
        assert_eq!(
            implicit_reasoning_effort("muse-glimmer-1.5-30b"),
            Some(ReasoningEffort::Medium)
        );
        assert_eq!(
            implicit_reasoning_effort("custom-spark-3704-home-arpa::muse-glimmer-1.5-30b"),
            Some(ReasoningEffort::Medium)
        );
        assert_eq!(
            implicit_reasoning_effort("muse-glimmer-1.5-30b@reasoning-low"),
            None
        );
        assert_eq!(
            implicit_reasoning_effort("muse-glimmer-1.0-30b"),
            Some(ReasoningEffort::Medium)
        );
    }

    #[test]
    fn session_effort_is_appended_after_the_channel_pin() {
        assert_eq!(
            model_id_with_reasoning("qwen3.8-flash-next", Some("high")),
            "qwen3.8-flash-next@reasoning-high"
        );
        assert_eq!(
            model_id_with_reasoning("qwen3.8-flash-next@reasoning-medium", Some("high")),
            "qwen3.8-flash-next@reasoning-high"
        );
        assert_eq!(
            model_id_with_reasoning("qwen3.8-flash-next", None),
            "qwen3.8-flash-next"
        );
        assert_eq!(
            model_id_with_reasoning("qwen3.8-flash-next", Some("  ")),
            "qwen3.8-flash-next"
        );
    }

    #[test]
    fn raw_model_id_strips_reasoning_suffix() {
        assert_eq!(
            raw_model_id("anthropic::claude-opus-4-5@reasoning-high"),
            "claude-opus-4-5"
        );
        assert_eq!(raw_model_id("o3@reasoning-medium"), "o3");
        assert_eq!(
            raw_model_id("openai-codex::gpt-5.6-sol@reasoning-max"),
            "gpt-5.6-sol"
        );
        assert_eq!(raw_model_id("gpt-4o"), "gpt-4o");
    }
}
