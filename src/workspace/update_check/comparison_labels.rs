//! Labels a version comparison: its version scheme, raw relation and user-facing status.

use super::{ModConfigJson, infer_version_scheme, VersionScheme, VersionRelation};

pub(super) fn resolved_scheme(config: &ModConfigJson, current: &str, latest: &str) -> VersionScheme
{
    if let Some(scheme) = config.version_scheme
    {
        return scheme;
    }
    return infer_version_scheme(current, latest);
}

pub(super) fn scheme_label(config: &ModConfigJson, current: &str, latest: &str) -> String
{
    if let Some(scheme) = config.version_scheme
    {
        return scheme.id().to_string();
    }
    return resolved_scheme(config, current, latest).id().to_string();
}

pub(super) fn status_label(current: Option<&str>, relation: VersionRelation) -> &'static str
{
    if current.is_none()
    {
        return "needs-version";
    }
    return match relation
    {
        VersionRelation::Newer => "update-available",
        VersionRelation::Same => "up-to-date",
        VersionRelation::Older => "installed-newer",
        VersionRelation::Unknown => "unknown",
    };
}
