//! Labels a version comparison: its version scheme, raw relation and user-facing status.

use super::{ModConfigJson, infer_version_scheme, VersionScheme, version_scheme_from_label, VersionRelation};

pub(super) fn scheme_label(config: &ModConfigJson, current: &str, latest: &str) -> String
{
    if let Some(scheme) = &config.version_scheme
    {
        return scheme.clone();
    }
    return match infer_version_scheme(current, latest)
    {
        VersionScheme::Numeric => "numeric".to_string(),
        VersionScheme::Semver => "semver".to_string(),
        VersionScheme::Calver => "calver".to_string(),
        VersionScheme::BuildId => "build-id".to_string(),
        VersionScheme::Unknown => "unknown".to_string(),
    };
}

pub(super) fn parse_scheme(label: &str) -> VersionScheme
{
    return match label
    {
        "manual" | "unknown" => VersionScheme::Unknown,
        other => version_scheme_from_label(other),
    };
}

pub(super) fn relation_label(relation: VersionRelation) -> &'static str
{
    return match relation
    {
        VersionRelation::Newer => "newer",
        VersionRelation::Same => "same",
        VersionRelation::Older => "older",
        VersionRelation::Unknown => "unknown",
    };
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
