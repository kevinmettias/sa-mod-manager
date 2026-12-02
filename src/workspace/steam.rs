use crate::prelude::{AppError, Path, PathBuf, Serialize};
use std::collections::BTreeMap;
use std::fs;

/// What Steam's own files say about one registered game install. The manager
/// reads these manifests rather than maintaining its own app-id or workshop
/// database: Steam owns that state.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SteamGameStatus
{
    pub(crate) instance_id: String,
    pub(crate) root: String,
    /// The Steam library root when the install sits under `<library>/steamapps/common`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) library: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) app_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    /// The `steamapps/common/<folder>` name the install lives under.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) common_folder: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) state_flags: Option<u64>,
    /// Installed workshop items from Steam's content folder for this app.
    pub(crate) workshop_items: usize,
}

struct SteamLibrary
{
    root: PathBuf,
    install_folder: String,
}

/// Read Steam state for the given game roots. Purely read-only: Steam remains
/// the authoritative owner of installations, app ids and workshop content.
pub(crate) fn collect_steam_status(roots: &[(String, PathBuf)]) -> Vec<SteamGameStatus>
{
    let mut statuses = Vec::new();
    for (instance_id, root) in roots
    {
        let Some(library) = steam_library_for(root) else
        {
            statuses.push(SteamGameStatus {
                instance_id: instance_id.clone(),
                root: root.display().to_string(),
                library: None,
                app_id: None,
                name: None,
                common_folder: None,
                state_flags: None,
                workshop_items: 0,
            });
            continue;
        };
        let steamapps = library.root.join("steamapps");
        let manifest = find_app_manifest(&steamapps, &library.install_folder);
        let app_id = manifest.as_ref().map(|(id, _)| id.clone());
        let fields = manifest.map(|(_, fields)| fields).unwrap_or_default();
        let workshop_items = app_id
            .as_deref()
            .map(|app_id| workshop_item_count(&steamapps, app_id))
            .unwrap_or(0);
        statuses.push(SteamGameStatus {
            instance_id: instance_id.clone(),
            root: root.display().to_string(),
            library: Some(library.root.display().to_string()),
            app_id,
            name: fields.get("name").cloned(),
            common_folder: Some(library.install_folder.clone()),
            state_flags: fields
                .get("stateflags")
                .and_then(|value| value.parse::<u64>().ok()),
            workshop_items,
        });
    }
    return statuses;
}

/// The Steam library an install belongs to: the nearest `steamapps` ancestor
/// and the `common/<folder>` it lives under. Nested game roots (GTA IV's
/// `GTAIV` under `Grand Theft Auto IV`) still resolve to their common folder.
fn steam_library_for(root: &Path) -> Option<SteamLibrary>
{
    let mut current = Some(root);
    while let Some(path) = current
    {
        if path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.eq_ignore_ascii_case("steamapps"))
        {
            let library_root = path.parent()?.to_path_buf();
            let common = path.join("common");
            let install_folder = common_folder_of(&common, root)?;
            return Some(SteamLibrary {
                root: library_root,
                install_folder,
            });
        }
        current = path.parent();
    }
    return None;
}

/// The name of the `common` child folder that contains the game root.
fn common_folder_of(common: &Path, root: &Path) -> Option<String>
{
    let entries = fs::read_dir(common).ok()?;
    for entry in entries.flatten()
    {
        let path = entry.path();
        if path.is_dir() && root.starts_with(&path)
        {
            return path.file_name()?.to_str().map(str::to_string);
        }
    }
    return None;
}

/// Whether a directory entry is one of Steam's `appmanifest_<id>.acf` files.
fn is_app_manifest(path: &Path) -> bool
{
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else
    {
        return false;
    };
    let extension_is_acf = path.extension().and_then(|ext| ext.to_str()) == Some("acf");
    return name.starts_with("appmanifest_") && extension_is_acf;
}

/// The manifest whose `installdir` matches the common folder, with its fields.
fn find_app_manifest(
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

/// Installed workshop items: Steam keeps one folder per item under
/// `steamapps/workshop/content/<appid>`.
fn workshop_item_count(steamapps: &Path, app_id: &str) -> usize
{
    let content = steamapps.join("workshop").join("content").join(app_id);
    let Ok(entries) = fs::read_dir(content) else
    {
        return 0;
    };
    return entries.flatten().filter(|entry| entry.path().is_dir()).count();
}

/// Top-level `AppState` fields from a Valve KeyValues manifest. Nested blocks
/// (`InstalledDepots`, `UserConfig`, …) are ignored: their keys are not app
/// fields, and their values must not overwrite one.
fn parse_app_state(text: &str) -> BTreeMap<String, String>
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
            depth += 1;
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
        if tokens.len() < 2
        {
            continue;
        }
        fields
            .entry(tokens[0].to_ascii_lowercase())
            .or_insert_with(|| tokens[1].clone());
    }
    return fields;
}

/// The first two quoted strings on a line, with Valve's backslash escapes.
fn quoted_tokens(line: &str) -> Vec<String>
{
    let mut tokens = Vec::new();
    let mut chars = line.chars();
    while let Some(ch) = chars.next()
    {
        if ch != '"'
        {
            continue;
        }
        let mut token = String::new();
        let mut escaped = false;
        for ch in chars.by_ref()
        {
            if escaped
            {
                token.push(ch);
                escaped = false;
            }
            else if ch == '\\'
            {
                escaped = true;
            }
            else if ch == '"'
            {
                break;
            }
            else
            {
                token.push(ch);
            }
        }
        tokens.push(token);
        if tokens.len() == 2
        {
            break;
        }
    }
    return tokens;
}

/// Format one status row for the text report.
pub(crate) fn steam_status_line(status: &SteamGameStatus) -> String
{
    let Some(library) = &status.library else
    {
        return format!("{}: not inside a Steam library ({})", status.instance_id, status.root);
    };
    let Some(app_id) = &status.app_id else
    {
        return format!(
            "{}: Steam library {} but no app manifest for its common folder",
            status.instance_id, library
        );
    };
    let name = status.name.as_deref().unwrap_or("unnamed app");
    let installed = match status.state_flags
    {
        Some(flags) if flags & 4 != 0 => "installed",
        Some(_) => "not fully installed",
        None => "state unknown",
    };
    return format!(
        "{}: app {app_id} \"{name}\" in {library} ({installed}, {} workshop item(s))",
        status.instance_id, status.workshop_items
    );
}

/// Reserved for callers that need to explain why Steam data is unavailable.
pub(crate) fn no_instances_error() -> AppError
{
    return AppError::Usage(
        "no registered game instances to inspect; run `games --register` first".to_string(),
    );
}

#[cfg(test)]
mod tests
{
    use super::*;
    use std::env;

    #[test]
    fn app_state_ignores_nested_sections()
    {
        let text = "\"AppState\"\n{\n\t\"appid\"\t\t\"42\"\n\t\"name\"\t\t\"Probe Game\"\n\t\"StateFlags\"\t\t\"4\"\n\t\"installdir\"\t\t\"Probe Game\"\n\t\"UserConfig\"\n\t{\n\t\t\"name\"\t\t\"nested\"\n\t}\n\t\"InstalledDepots\"\n\t{\n\t\t\"42\"\n\t\t{\n\t\t\t\"installdir\"\t\t\"nested-depot\"\n\t\t}\n\t}\n}\n";
        let fields = parse_app_state(text);
        assert_eq!(fields.get("appid").map(String::as_str), Some("42"));
        assert_eq!(fields.get("name").map(String::as_str), Some("Probe Game"));
        assert_eq!(fields.get("stateflags").map(String::as_str), Some("4"));
        assert_eq!(
            fields.get("installdir").map(String::as_str),
            Some("Probe Game")
        );
    }

    #[test]
    fn status_links_a_nested_game_root_to_its_manifest_and_workshop()
    {
        let library = env::temp_dir().join(format!(
            "sa-mod-manager-steam-library-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        ));
        let common = library.join("steamapps").join("common").join("Probe Game");
        let root = common.join("nested");
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(
            library.join("steamapps").join("appmanifest_42.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"42\"\n\t\"name\"\t\t\"Probe Game\"\n\t\"StateFlags\"\t\t\"4\"\n\t\"installdir\"\t\t\"Probe Game\"\n}\n",
        )
        .expect("write manifest");
        fs::create_dir_all(
            library
                .join("steamapps")
                .join("workshop")
                .join("content")
                .join("42")
                .join("1001"),
        )
        .expect("create workshop fixture");

        let statuses = collect_steam_status(&[("probe".to_string(), root)]);
        assert_eq!(statuses.len(), 1);
        let status = &statuses[0];
        assert_eq!(status.app_id.as_deref(), Some("42"));
        assert_eq!(status.name.as_deref(), Some("Probe Game"));
        assert_eq!(status.state_flags, Some(4));
        assert_eq!(status.workshop_items, 1);
        assert!(status.library.is_some());
        fs::remove_dir_all(&library).expect("remove fixture");
    }

    #[test]
    fn a_root_outside_steam_is_reported_honestly()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-steam-plain-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let statuses = collect_steam_status(&[("plain".to_string(), root.clone())]);
        assert!(statuses[0].library.is_none());
        assert!(statuses[0].app_id.is_none());
        assert!(steam_status_line(&statuses[0]).contains("not inside a Steam library"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
