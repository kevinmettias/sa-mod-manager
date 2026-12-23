//! ModLoader managed-profile rendering through the package-declared
//! `modloader_ini` plugin operation.

use std::collections::BTreeMap;

pub(crate) struct ModLoaderManagedProfileRender<'a>
{
    pub(crate) existing: Option<&'a str>,
    pub(crate) profile: &'a str,
    pub(crate) parent: &'a str,
    pub(crate) limit: i32,
    pub(crate) folder_priorities: &'a BTreeMap<String, i32>,
    pub(crate) ignore_folders: &'a [String],
    pub(crate) ignore_files: &'a [String],
}

pub(crate) fn modloader_managed_profile_name(profile_name: &str) -> String
{
    let mut payload = serde_json::json!({ "profile": profile_name });
    if let Some(response) = super::invoke_modloader_ini("managed_profile_name", &mut payload)
        && let Some(name) = response.get("name").and_then(serde_json::Value::as_str)
    {
        return name.to_string();
    }
    return format!("SAMM_{profile_name}");
}

pub(crate) fn modloader_managed_parent(active: &str) -> String
{
    let mut payload = serde_json::json!({ "active": active });
    if let Some(response) = super::invoke_modloader_ini("managed_parent", &mut payload)
        && let Some(parent) = response.get("parent").and_then(serde_json::Value::as_str)
    {
        return parent.to_string();
    }
    return if active.to_ascii_lowercase().starts_with("samm_")
    {
        "Default".to_string()
    }
    else
    {
        active.to_string()
    };
}

pub(crate) fn render_modloader_managed_profile(
    request: ModLoaderManagedProfileRender<'_>,
) -> Option<String>
{
    let priorities = serde_json::to_value(request.folder_priorities).ok()?;
    let mut payload = serde_json::json!({
        "existing": request.existing,
        "profile": request.profile,
        "parent": request.parent,
        "limit": request.limit,
        "folder_priorities": priorities,
        "ignore_folders": request.ignore_folders,
        "ignore_files": request.ignore_files,
    });
    let response = super::invoke_modloader_ini("render_managed_profile", &mut payload)?;
    return response
        .get("rendered")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
}
