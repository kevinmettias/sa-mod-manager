//! ModLoader `[Folder.Config]` edits through the package-declared
//! `modloader_ini` plugin operation.

pub(crate) const MODLOADER_DEFAULT_PRIORITY_LIMIT: i32 = 100;

pub(crate) struct FolderConfigEdit<'a>
{
    pub(crate) text: &'a str,
    pub(crate) key: &'a str,
    pub(crate) value: &'a str,
}

pub(crate) fn modloader_active_profile(ini: &str) -> String
{
    let mut payload = serde_json::json!({ "text": ini });
    if let Some(response) = super::invoke_modloader_ini("active_profile", &mut payload)
        && let Some(profile) = response.get("profile").and_then(serde_json::Value::as_str)
    {
        return profile.to_string();
    }
    return "Default".to_string();
}

pub(crate) fn modloader_priority_limit(ini: &str) -> i32
{
    let mut payload = serde_json::json!({ "text": ini });
    if let Some(response) = super::invoke_modloader_ini("priority_limit", &mut payload)
        && let Some(limit) = response.get("limit").and_then(serde_json::Value::as_i64)
        && let Ok(limit) = i32::try_from(limit)
    {
        return limit;
    }
    return MODLOADER_DEFAULT_PRIORITY_LIMIT;
}

pub(crate) fn set_folder_config_profile(text: &str, profile: &str) -> String
{
    let mut payload = serde_json::json!({ "text": text, "profile": profile });
    if let Some(response) = super::invoke_modloader_ini("set_profile", &mut payload)
        && let Some(updated) = response.get("text").and_then(serde_json::Value::as_str)
    {
        return updated.to_string();
    }
    return text.to_string();
}

pub(crate) fn set_folder_config_value(edit: FolderConfigEdit<'_>) -> String
{
    let mut payload = serde_json::json!({
        "text": edit.text,
        "key": edit.key,
        "value": edit.value,
    });
    if let Some(response) = super::invoke_modloader_ini("set_value", &mut payload)
        && let Some(updated) = response.get("text").and_then(serde_json::Value::as_str)
    {
        return updated.to_string();
    }
    return edit.text.to_string();
}
