//! Loader sandbox path helpers through the package-declared `modloader_ini`
//! plugin, with package-declared folder and extension vocabularies.

fn is_reserved_fallback(folder: &str) -> bool
{
    return folder.starts_with('.') || folder == "(root)";
}

fn folder_fallback(target: &str, loader_words: &[String]) -> String
{
    let mut segments = target.split('/');
    while let Some(segment) = segments.next()
    {
        if loader_words.iter().any(|word| return word.eq_ignore_ascii_case(segment))
        {
            return segments.next().unwrap_or("(root)").to_string();
        }
    }
    return "(root)".to_string();
}

fn folder_from_target_fallback(target: &str, loader_words: &[String]) -> Option<String>
{
    let mut segments = target.split('/').filter(|segment| return !segment.is_empty());
    let mut found_root = false;
    for segment in segments.by_ref()
    {
        if loader_words.iter().any(|word| return word.eq_ignore_ascii_case(segment))
        {
            found_root = true;
            break;
        }
    }
    if !found_root
    {
        return None;
    }
    let folder = segments.next()?.to_string();
    if is_reserved_fallback(&folder)
    {
        return None;
    }
    return Some(folder);
}

pub(crate) fn modloader_folder(target: &str) -> String
{
    let loader_words = crate::constants::loader_component_words();
    let mut payload = serde_json::json!({ "target": target, "loader_words": loader_words });
    if let Some(response) = super::invoke_modloader_ini("sandbox_folder", &mut payload)
        && let Some(folder) = response.get("folder").and_then(serde_json::Value::as_str)
    {
        return folder.to_string();
    }
    return folder_fallback(target, &loader_words);
}

pub(crate) fn is_reserved_modloader_folder(folder: &str) -> bool
{
    let mut payload = serde_json::json!({ "folder": folder });
    if let Some(response) = super::invoke_modloader_ini("is_reserved_sandbox", &mut payload)
        && let Some(reserved) = response.get("reserved").and_then(serde_json::Value::as_bool)
    {
        return reserved;
    }
    return is_reserved_fallback(folder);
}

pub(crate) fn modloader_virtual_asset(target: &str) -> Option<String>
{
    let mut payload = serde_json::json!({
        "target": target,
        "loader_words": crate::constants::loader_component_words(),
        "archive_extensions": crate::settings::archive_extensions(),
        "streamed_extensions": crate::settings::streamed_asset_extensions(),
    });
    let response = super::invoke_modloader_ini("sandbox_virtual_asset", &mut payload)?;
    return response
        .get("asset")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
}

pub(crate) fn modloader_folder_from_target(target: &str) -> Option<String>
{
    let loader_words = crate::constants::loader_component_words();
    let mut payload = serde_json::json!({ "target": target, "loader_words": loader_words });
    if let Some(response) = super::invoke_modloader_ini("sandbox_folder_from_target", &mut payload)
    {
        return response
            .get("folder")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string);
    }
    return folder_from_target_fallback(target, &loader_words);
}
