//! Finding and reading the `appmanifest_<id>.acf` Steam keeps for an installed app.

use crate::prelude::Path;
use std::collections::BTreeMap;
use std::fs;
use super::quoted_tokens;

/// The manifest whose `installdir` matches the common folder, with its fields.
pub(super) fn find_app_manifest(
    steamapps: &Path,
    install_folder: &str,
) -> Option<(String, BTreeMap<String, String>)>
{
    let entries = fs::read_dir(steamapps).ok()?;
    for entry in entries.flatten()
    {
        let path = entry.path();
        let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
        if !is_app_manifest(&path)
        {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else
        {
            continue;
        };
        let fields = parse_app_state(&text);
        let Some(found_folder) = fields.get("installdir") else
        {
            continue;
        };
        if !found_folder.eq_ignore_ascii_case(install_folder)
        {
            continue;
        }
        let app_id = fields
            .get("appid")
            .cloned()
            .or_else(|| name.strip_prefix("appmanifest_")?.strip_suffix(".acf").map(str::to_string))?;
        return Some((app_id, fields));
    }
    return None;
}

/// Whether a directory entry is one of Steam's `appmanifest_<id>.acf` files.
pub(super) fn is_app_manifest(path: &Path) -> bool
{
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else
    {
        return false;
    };
    let extension_is_acf = path.extension().and_then(|ext| ext.to_str()) == Some("acf");
    return name.starts_with("appmanifest_") && extension_is_acf;
}

/// Top-level `AppState` fields from a Valve KeyValues manifest. Nested blocks
/// (`InstalledDepots`, `UserConfig`, …) are ignored: their keys are not app
/// fields, and their values must not overwrite one.
pub(super) fn parse_app_state(text: &str) -> BTreeMap<String, String>
{
    let mut fields = BTreeMap::new();
    let mut depth = 0usize;
    for raw in text.lines()
    {
        let line = raw.trim();
        if line.is_empty()
        {
            continue;
        }
        if line == "{"
        {
            depth = depth.saturating_add(1);
            continue;
        }
        if line == "}"
        {
            depth = depth.saturating_sub(1);
            continue;
        }
        if depth != 1
        {
            continue;
        }
        let tokens = quoted_tokens(line);
        let [key, value, ..] = tokens.as_slice() else
        {
            continue;
        };
        fields
            .entry(key.to_ascii_lowercase())
            .or_insert_with(|| value.clone());
    }
    return fields;
}
