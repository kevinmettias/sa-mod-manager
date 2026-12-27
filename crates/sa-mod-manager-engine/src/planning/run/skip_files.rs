//! A profile's `skip_files` patterns: files no run copies, whichever mod ships them.

use super::{ProfileJson, BTreeMap};

/// The profile's `skip_files` patterns, as a run reads them: files no run
/// copies, whichever mod ships them.
pub(crate) fn profile_skip_files(profile: &ProfileJson) -> Vec<String>
{
    return extract_profile_list(&profile.extra, "skip_files");
}

/// Read a string array such as `skip_files` from the profile's unmodeled map.
pub(super) fn extract_profile_list(
    extra: &BTreeMap<String, serde_json::Value>,
    key: &str,
) -> Vec<String>
{
    return extra
        .get(key)
        .and_then(serde_json::Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(serde_json::Value::as_str)
                .map(|text| text.trim().to_string())
                .filter(|text| !text.is_empty())
                .collect()
        })
        .unwrap_or_default();
}
