//! The recorded version a mod's update checks compare from.

use super::ModConfigJson;

/// A recorded version as update checks compare it: trimmed, absent when blank.
pub(crate) fn recorded_version(version: Option<&str>) -> Option<String>
{
    return version
        .map(str::trim)
        .filter(|version| !version.is_empty())
        .map(str::to_string);
}

/// The version a mod's update checks start from: its recorded release.
pub(crate) fn installed_release_version(config: &ModConfigJson) -> Option<String>
{
    return recorded_version(config.release_version.as_deref());
}
