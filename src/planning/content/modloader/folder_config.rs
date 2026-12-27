//! The settings of the loader's config that hold for all its profiles: which
//! one is in use, and the highest priority.

use super::{LoaderProfiles, LoaderRules};
use crate::capabilities::package_store::LEAST_PRIORITY_LIMIT;

impl LoaderRules
{
    /// The highest priority `ini` allows.
    pub(crate) fn priority_limit(&self, ini: &str) -> i32
    {
        return self
            .ask("priority_limit", serde_json::json!({ "text": ini }))
            .and_then(|response| return response.get("limit").and_then(serde_json::Value::as_i64))
            .and_then(|limit| return i32::try_from(limit).ok())
            .unwrap_or(self.scale().limit)
            .max(LEAST_PRIORITY_LIMIT);
    }

    /// `text` with one of those settings set to `value`.
    #[cfg(test)]
    pub(crate) fn set_config_value(&self, text: &str, key: &str, value: &str) -> String
    {
        let payload = serde_json::json!({ "text": text, "key": key, "value": value });
        return answered_text(self.ask("set_value", payload), "text").unwrap_or_else(|| return text.to_string());
    }
}

impl LoaderProfiles<'_>
{
    /// The profile `ini` puts in use, which the game reads its rules from.
    pub(crate) fn active(&self, ini: &str) -> String
    {
        return answered_text(self.rules.ask("active_profile", serde_json::json!({ "text": ini })), "profile")
            .unwrap_or_else(|| return self.declared.default.clone());
    }

    /// `text` with `profile` put in use.
    pub(crate) fn activate(&self, text: &str, profile: &str) -> String
    {
        let payload = serde_json::json!({ "text": text, "profile": profile });
        return answered_text(self.rules.ask("set_profile", payload), "text").unwrap_or_else(|| return text.to_string());
    }
}

/// A text field of the plugin's answer.
pub(super) fn answered_text(response: Option<serde_json::Value>, field: &str) -> Option<String>
{
    return response?.get(field)?.as_str().map(str::to_string);
}
