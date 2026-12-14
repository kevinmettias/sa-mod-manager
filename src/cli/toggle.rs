//! Whether a verb enables or clears its setting, and the on/off word parser.

use crate::prelude::AppError;
use super::usage_error;

/// Whether a `profile-*`/`step-*` verb enables or clears its setting.
#[derive(Clone, Copy)]
pub(super) enum Toggle
{
    Enable,
    Disable,
}

impl Toggle
{
    pub(super) fn is_enabled(self) -> bool
    {
        return matches!(self, Toggle::Enable);
    }

    pub(super) fn from_enabled(value: bool) -> Self
    {
        return if value { Toggle::Enable } else { Toggle::Disable };
    }
}

pub(super) fn parse_on_off(value: &str) -> Result<bool, AppError>
{
    return match value.to_ascii_lowercase().as_str()
    {
        "on" | "true" | "enable" | "enabled" | "yes" => Ok(true),
        "off" | "false" | "disable" | "disabled" | "no" => Ok(false),
        _ => Err(usage_error("expected on or off")),
    };
}
