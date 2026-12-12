/// A VDF key/value pair is two tokens; Steam's state flag 4 means the app
/// still needs an update.
const KEY_VALUE_TOKENS: usize = 2;
const STEAM_STATE_UPDATE_REQUIRED: u64 = 4;
use crate::prelude::{AppError, Path, PathBuf, Serialize};
use std::collections::BTreeMap;
use std::env;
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
    /// The app manifest's `buildid`; changes when Steam updates the game.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) build_id: Option<u64>,
    /// The app manifest's `LastUpdated` unix timestamp; a second update signal
    /// when Steam revalidates without changing the build id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) last_updated: Option<u64>,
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
                build_id: None,
                last_updated: None,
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
            build_id: fields.get("buildid").and_then(|value| value.parse::<u64>().ok()),
            last_updated: fields
                .get("lastupdated")
                .and_then(|value| value.parse::<u64>().ok()),
            workshop_items,
        });
    }
    return statuses;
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

/// The Steam library root an install lives in.
pub(crate) fn steam_library_root_for_game(root: &Path) -> Option<PathBuf>
{
    return steam_library_for(root).map(|library| library.root);
}

/// Every Steam library root the client knows: the libraries listed in the
/// Steam client's `libraryfolders.vdf`, plus the libraries registered installs
/// already live in. The client stays the authority for which libraries exist.
pub(crate) fn collect_steam_library_roots(registered_roots: &[PathBuf]) -> Vec<PathBuf>
{
    return collect_steam_library_roots_with(registered_roots, &steam_client_roots());
}

fn collect_steam_library_roots_with(registered_roots: &[PathBuf], clients: &[PathBuf]) -> Vec<PathBuf>
{
    let mut steam_clients: Vec<PathBuf> = clients.to_vec();
    for root in registered_roots
    {
        if let Some(library) = steam_library_root_for_game(root)
        {
            steam_clients.push(library);
        }
    }
    let mut libraries: Vec<PathBuf> = Vec::new();
    for client in steam_clients
    {
        let manifest = client.join("steamapps").join("libraryfolders.vdf");
        let Ok(text) = fs::read_to_string(&manifest) else
        {
            continue;
        };
        for path in parse_library_paths(&text)
        {
            if !path.is_dir()
            {
                continue;
            }
            if libraries.iter().any(|known| is_same_path(known, &path))
            {
                continue;
            }
            libraries.push(path);
        }
    }
    libraries.sort();
    return libraries;
}

/// `"path" "D:\SteamLibrary"` rows of a `libraryfolders.vdf`.
fn parse_library_paths(text: &str) -> Vec<PathBuf>
{
    let mut paths = Vec::new();
    for line in text.lines()
    {
        let trimmed = line.trim();
        let Some(rest) = trimmed.strip_prefix("\"path\"") else
        {
            continue;
        };
        let mut quoted = rest.split('"');
        quoted.next();
        let Some(value) = quoted.next() else
        {
            continue;
        };
        let path = value.replace("\\\\", "\\");
        if !path.is_empty()
        {
            paths.push(PathBuf::from(path));
        }
    }
    return paths;
}

/// Every place a Steam client can be installed, most likely first: the
/// folders Windows records for it, then Steam's default locations. Every
/// caller that looks for the client (its library list, its config, its
/// cloud saves) asks here.
pub(crate) fn steam_client_roots() -> Vec<PathBuf>
{
    return steam_client_roots_from(registry_steam_roots());
}

/// `reported` first (the folders Windows records), then Steam's defaults.
fn steam_client_roots_from(reported: Vec<PathBuf>) -> Vec<PathBuf>
{
    let mut roots: Vec<PathBuf> = Vec::new();
    let defaults = ["ProgramFiles(x86)", "ProgramFiles", "ProgramW6432", "LOCALAPPDATA"]
        .into_iter()
        .filter_map(env::var_os)
        .map(|base| PathBuf::from(base).join("Steam"));
    for root in reported.into_iter().chain(defaults)
    {
        if !roots.iter().any(|known| is_same_path(known, &root))
        {
            roots.push(root);
        }
    }
    return roots;
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SteamLibraryInstall
{
    pub(crate) display_name: String,
    pub(crate) adapter: String,
    pub(crate) root: String,
    pub(crate) registered: bool,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SteamLibraryInventory
{
    pub(crate) path: String,
    pub(crate) installs: Vec<SteamLibraryInstall>,
}

/// Supported game installs found in each Steam library, marking the ones the
/// manager already knows. Read-only: registration stays an explicit command.
pub(crate) fn collect_steam_library_inventory(
    registered_roots: &[PathBuf],
) -> Vec<SteamLibraryInventory>
{
    let registered: Vec<String> = registered_roots
        .iter()
        .map(|root| comparable_path(&root.to_string_lossy()))
        .collect();
    let mut inventory = Vec::new();
    for library in collect_steam_library_roots(registered_roots)
    {
        let common = library.join("steamapps").join("common");
        let installs = crate::prelude::discover_installs(&[common])
            .into_iter()
            .map(|install| {
                let root = install.root.clone();
                let known = registered.contains(&comparable_path(&root));
                return SteamLibraryInstall {
                    display_name: install.display_name,
                    adapter: install.adapter.as_str().to_string(),
                    root,
                    registered: known,
                };
            })
            .collect();
        inventory.push(SteamLibraryInventory {
            path: library.display().to_string(),
            installs,
        });
    }
    return inventory;
}

/// Paths as the registry and Steam write them differ in separators and
/// casing; compare one canonical spelling.
fn comparable_path(path: &str) -> String
{
    return path
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_ascii_lowercase();
}

/// Text rendering for `steam libraries`; the CLI handles only JSON.
pub(crate) fn render_steam_libraries(inventory: &[SteamLibraryInventory]) -> String
{
    let mut rows = vec![format!("steam libraries: {}", inventory.len())];
    for library in inventory
    {
        rows.push(format!(
            "  {}: {} supported install(s)",
            library.path,
            library.installs.len()
        ));
        for install in &library.installs
        {
            let state = if install.registered
                        {
                "registered"
                        }
            else
                        {
                "not registered"
                        };
            rows.push(format!(
                "    {} [{}] {} ({state})",
                install.display_name, install.adapter, install.root
            ));
        }
    }
    return rows.join("
");
}

/// Read Steam's installed-item manifest for one app. Steam owns the item list;
/// the manager only reports it, so a future import can reference the same
/// content Steam downloads instead of mirroring subscription state.
pub(crate) fn collect_workshop_inventory(
    library: &Path,
    app_id: &str,
) -> Result<WorkshopInventory, AppError>
{
    let steamapps = library.join("steamapps");
    let manifest = steamapps
        .join("workshop")
        .join(format!("appworkshop_{app_id}.acf"));
    let text = fs::read_to_string(&manifest).map_err(|err| {
        AppError::Usage(format!(
            "no readable workshop manifest for app {app_id} at {}: {err}",
            manifest.display()
        ))
    })?;
    let mut items = parse_workshop_items(&text);
    for item in &mut items
    {
        let content = steamapps
            .join("workshop")
            .join("content")
            .join(app_id)
            .join(&item.id);
        if content.is_dir()
        {
            item.content_folder = Some(content.display().to_string());
        }
    }
    items.sort_by(|left, right| left.id.cmp(&right.id));
    let total_bytes = items.iter().map(|item| item.bytes).sum();
    return Ok(WorkshopInventory {
        app_id: app_id.to_string(),
        library: library.display().to_string(),
        items,
        total_bytes,
    });
}

fn is_same_path(left: &Path, right: &Path) -> bool
{
    return left
        .to_string_lossy()
        .eq_ignore_ascii_case(&right.to_string_lossy());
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

/// One installed Steam Workshop item from Steam's own manifest.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct WorkshopItem
{
    pub(crate) id: String,
    pub(crate) bytes: u64,
    pub(crate) updated_unix: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) manifest: Option<String>,
    /// The downloaded content folder, when Steam has it on disk.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) content_folder: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct WorkshopInventory
{
    pub(crate) app_id: String,
    pub(crate) library: String,
    pub(crate) items: Vec<WorkshopItem>,
    pub(crate) total_bytes: u64,
}

/// The name of the `common` child folder that contains the game root.
fn common_folder_of(common: &Path, root: &Path) -> Option<String>
{
    let entries = fs::read_dir(common).ok()?;
    for entry in entries.flatten()
    {
        let path = entry.path();
        // Windows folders match whatever their case, and the root arrives
        // spelled however it was typed (Steam's registry spells it lowercase).
        if path.is_dir() && has_ignoring_case_prefix(root, &path)
        {
            return path.file_name()?.to_str().map(str::to_string);
        }
    }
    return None;
}

/// Whether `path` is `folder` or lies inside it, comparing each folder name
/// without regard to case.
fn has_ignoring_case_prefix(path: &Path, folder: &Path) -> bool
{
    let fold = |path: &Path| -> Vec<String> {
        return path
            .components()
            .map(|component| component.as_os_str().to_string_lossy().to_lowercase())
            .collect();
    };
    let path = fold(path);
    let folder = fold(folder);
    return path.len() >= folder.len() && path[..folder.len()] == folder[..];
}
