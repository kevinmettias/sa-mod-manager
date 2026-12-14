use std::env;
use crate::prelude::{AppError, Path, PathBuf, Serialize};
/// A VDF key/value pair is two tokens; Steam's state flag 4 means the app
/// still needs an update.
const KEY_VALUE_TOKENS: usize = 2;
const STEAM_STATE_UPDATE_REQUIRED: u64 = 4;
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
const HKEY_CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
const HKEY_LOCAL_MACHINE: isize = 0x8000_0002_u32 as i32 as isize;
/// Where Windows records the Steam client: the user's `SteamPath`, then the
/// machine-wide `InstallPath` the installer writes.
#[cfg(windows)]
fn registry_steam_roots() -> Vec<PathBuf>
{
    return [
        (HKEY_CURRENT_USER, "Software\\Valve\\Steam", "SteamPath"),
        (HKEY_LOCAL_MACHINE, "SOFTWARE\\WOW6432Node\\Valve\\Steam", "InstallPath"),
        (HKEY_LOCAL_MACHINE, "SOFTWARE\\Valve\\Steam", "InstallPath"),
    ]
    .into_iter()
    .filter_map(|(hive, key, value)| registry_string(hive, key, value))
    .filter(|path| !path.trim().is_empty())
    .map(|path| {
        let backslashed = path.replace('/', "\\");
        return PathBuf::from(backslashed);
    })
    .collect();
}

#[cfg(not(windows))]
fn registry_steam_roots() -> Vec<PathBuf>
{
    return Vec::new();
}

const RRF_RT_REG_SZ: u32 = 0x0000_0002;
const BYTES_PER_UNIT: usize = 2;
/// A string value from the Windows registry, if it is set.
#[cfg(windows)]
fn registry_string(hive: isize, key: &str, value: &str) -> Option<String>
{
    use std::ffi::c_void;

    #[link(name = "advapi32")]
    unsafe extern "system"
    {
        fn RegGetValueW(
            hive: isize,
            key: *const u16,
            value: *const u16,
            flags: u32,
            kind: *mut u32,
            data: *mut c_void,
            size: *mut u32,
        ) -> i32;
    }

    let wide = |text: &str| text.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let key = wide(key);
    let value = wide(value);
    let mut size: u32 = 0;
    // SAFETY: both names are NUL-terminated UTF-16 buffers that outlive the call, a null data pointer asks only for the size, and `size` is a live u32.
    let status = unsafe {
        RegGetValueW(hive, key.as_ptr(), value.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), std::ptr::null_mut(), &mut size)
    };
    if status != 0 || size == 0
    {
        return None;
    }
    let mut buffer = vec![0u16; usize::try_from(size).ok()?.div_ceil(BYTES_PER_UNIT)];
    // SAFETY: `buffer` holds at least `size` bytes, as the call just reported, and stays alive across the call; `size` is updated to the bytes written.
    let status = unsafe {
        RegGetValueW(
            hive,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status != 0
    {
        return None;
    }
    let length = buffer.iter().position(|&unit| unit == 0).unwrap_or(buffer.len());
    return Some(String::from_utf16_lossy(&buffer[..length]));
}

/// Entries of the `WorkshopItemsInstalled` block. Each item id owns a nested
/// block of `size`/`timeupdated`/`manifest` fields.
fn parse_workshop_items(text: &str) -> Vec<WorkshopItem>
{
    let mut items = Vec::new();
    let mut depth = 0usize;
    let mut installed_depth = 0usize;
    let mut in_installed = false;
    let mut current: Option<WorkshopItem> = None;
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
            if in_installed && depth == installed_depth + 1
            {
                items.extend(current.take());
            }
            else if in_installed && depth == installed_depth
            {
                in_installed = false;
            }
            depth = depth.saturating_sub(1);
            continue;
        }
        let tokens = quoted_tokens(line);
        if !in_installed
        {
            if is_workshop_installed_header(depth, &tokens)
            {
                in_installed = true;
                installed_depth = depth + 1;
            }
            continue;
        }
        if depth == installed_depth && tokens.len() == 1
        {
            items.extend(current.take());
            current = Some(WorkshopItem {
                id: tokens[0].clone(),
                bytes: 0,
                updated_unix: 0,
                manifest: None,
                content_folder: None,
            });
            continue;
        }
        if depth == installed_depth + 1 && tokens.len() >= KEY_VALUE_TOKENS
        {
            apply_workshop_field(current.as_mut(), &tokens);
        }
    }
    return items;
}

/// Whether a line opens the `WorkshopItemsInstalled` block.
fn is_workshop_installed_header(depth: usize, tokens: &[String]) -> bool
{
    let at_workshop_level = depth == 1;
    let names_the_block = tokens.len() == 1;
    return at_workshop_level
        && names_the_block
        && tokens[0].eq_ignore_ascii_case("WorkshopItemsInstalled");
}

/// Apply one `size`/`timeupdated`/`manifest` field line to the open item.
fn apply_workshop_field(item: Option<&mut WorkshopItem>, tokens: &[String])
{
    let Some(item) = item else
    {
        return;
    };
    match tokens[0].to_ascii_lowercase().as_str()
    {
        "size" => item.bytes = tokens[1].parse().unwrap_or(0),
        "timeupdated" => item.updated_unix = tokens[1].parse().unwrap_or(0),
        "manifest" => item.manifest = Some(tokens[1].clone()),
        _ =>
        {}
    }
}

/// Format one workshop inventory row for the text report.
pub(crate) fn workshop_item_line(item: &WorkshopItem) -> String
{
    let downloaded = if item.content_folder.is_some()
    {
        "downloaded"
    }
    else
    {
        "not downloaded"
    };
    return format!(
        "{}: {} byte(s), updated unix {} ({downloaded})",
        item.id, item.bytes, item.updated_unix
    );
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
        if tokens.len() < KEY_VALUE_TOKENS
        {
            continue;
        }
        fields
            .entry(tokens[0].to_ascii_lowercase())
            .or_insert_with(|| tokens[1].clone());
    }
    return fields;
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
        Some(flags) if flags & STEAM_STATE_UPDATE_REQUIRED != 0 => "installed",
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

/// Text rendering for `steam status`; the CLI handles only JSON.
pub(crate) fn render_steam_status(statuses: &[SteamGameStatus]) -> String
{
    let mut rows = vec![format!("steam: {} registered install(s)", statuses.len())];
    for status in statuses
    {
        rows.push(format!("  {}", steam_status_line(status)));
    }
    return rows.join("
");
}

/// Text rendering for `steam workshop`; the CLI handles only JSON.
pub(crate) fn render_workshop_inventory(inventory: &WorkshopInventory) -> String
{
    let mut rows = vec![format!(
        "workshop app {}: {} item(s), {} byte(s) in {}",
        inventory.app_id,
        inventory.items.len(),
        inventory.total_bytes,
        inventory.library
    )];
    for item in &inventory.items
    {
        rows.push(format!("  {}", workshop_item_line(item)));
    }
    return rows.join("
");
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
        if tokens.len() == KEY_VALUE_TOKENS
        {
            break;
        }
    }
    return tokens;
}

#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
    use super::*;

    /// Fixture values: the Steam status under judgment is what these name.
    const SAMPLE_STATE_FLAGS: u64 = 4;
    const SAMPLE_BUILD_ID: u64 = 9001;
    const SAMPLE_UPDATED_UNIX: u64 = 1_766_000_000;
    const SAMPLE_COUNT: usize = 2;
    const SAMPLE_SMALL_BYTES: u64 = 10;
    const SAMPLE_ITEM_UPDATED_UNIX: u64 = 5;
    const SAMPLE_LARGE_BYTES: u64 = 20;
    const SAMPLE_TOTAL_BYTES: u64 = 30;
    const BACKSLASH_BYTE: u8 = 92;
    const QUOTE_BYTE: u8 = 34;

    #[test]
    fn a_steam_client_installed_outside_program_files_is_found()
    {
        // Steam is often installed on another drive (`D:\Steam`), and
        // Windows records where. Only Program Files and the local app data
        // folder were tried, so that client was never found: its library
        // list went unread, so installs in its other libraries went
        // undiscovered, the launch prompt could not find its config, and its
        // cloud saves were not snapshotted.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-steam-client-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let client = root.join("Steam");
        let library = root.join("SteamLibrary");
        fs::create_dir_all(client.join("steamapps")).fixture("the Steam client");
        fs::create_dir_all(&library).fixture("the other library");
        let escaped = library.display().to_string().replace('\\', "\\\\");
        fs::write(
            client.join("steamapps").join("libraryfolders.vdf"),
            format!("\"libraryfolders\"\n{{\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{escaped}\"\n\t}}\n}}\n"),
        )
        .fixture("the client's library list");

        let clients = steam_client_roots_from(vec![client.clone()]);

        assert_eq!(clients.first(), Some(&client), "the recorded client comes first: {clients:?}");
        let libraries = collect_steam_library_roots_with(&[], &clients);
        assert!(libraries.iter().any(|found| is_same_path(found, &library)), "{libraries:?}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[cfg(windows)]
    #[test]
    fn the_steam_client_windows_records_leads_the_candidates()
    {
        let reported = registry_steam_roots();
        assert!(reported.iter().all(|root| root.is_absolute()), "{reported:?}");
        if let Some(first) = reported.first()
        {
            let clients = steam_client_roots();
            assert!(clients.first().is_some_and(|client| is_same_path(client, first)), "{clients:?}");
        }
        println!("reported Steam clients: {reported:?}");
    }

    #[test]
    fn a_game_folder_spelled_in_another_case_is_found_in_its_library()
    {
        // Windows folders match whatever their case, and a game folder reaches
        // the manager spelled however it was typed (or as Steam's registry
        // spells it, in lowercase). Its library was matched against the folder
        // names on disk case-sensitively, so such a folder read as outside
        // Steam: its app id, workshop items and launch prompt were never found.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-steam-case-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("SteamLibrary").join("steamapps").join("common").join("GTA Test");
        fs::create_dir_all(&game).fixture("the installed game");
        let typed = PathBuf::from(game.display().to_string().to_lowercase());

        let library = steam_library_for(&typed);

        assert_eq!(
            library.as_ref().map(|library| library.install_folder.as_str()),
            Some("GTA Test"),
            "{}",
            typed.display()
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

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
        fs::create_dir_all(&root).fixture("create fixture");
        fs::write(
            library.join("steamapps").join("appmanifest_42.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"42\"\n\t\"name\"\t\t\"Probe Game\"\n\t\"StateFlags\"\t\t\"4\"\n\t\"buildid\"\t\t\"9001\"\n\t\"LastUpdated\"\t\t\"1766000000\"\n\t\"installdir\"\t\t\"Probe Game\"\n}\n",
        )
        .fixture("write manifest");
        fs::create_dir_all(
            library
                .join("steamapps")
                .join("workshop")
                .join("content")
                .join("42")
                .join("1001"),
        )
        .fixture("create workshop fixture");

        let statuses = collect_steam_status(&[("probe".to_string(), root)]);
        assert_eq!(statuses.len(), 1);
        let status = &statuses[0];
        assert_eq!(status.app_id.as_deref(), Some("42"));
        assert_eq!(status.name.as_deref(), Some("Probe Game"));
        assert_eq!(status.state_flags, Some(SAMPLE_STATE_FLAGS));
        assert_eq!(status.build_id, Some(SAMPLE_BUILD_ID));
        assert_eq!(status.last_updated, Some(SAMPLE_UPDATED_UNIX));
        assert_eq!(status.workshop_items, 1);
        assert!(status.library.is_some());
        fs::remove_dir_all(&library).fixture("remove fixture");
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
        fs::create_dir_all(&root).fixture("create fixture");
        let statuses = collect_steam_status(&[("plain".to_string(), root.clone())]);
        assert!(statuses[0].library.is_none());
        assert!(statuses[0].app_id.is_none());
        assert!(steam_status_line(&statuses[0]).contains("not inside a Steam library"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn workshop_items_parse_only_the_installed_block()
    {
        let text = "\"AppWorkshop\"\n{\n\t\"appid\"\t\t\"42\"\n\t\"WorkshopItemsInstalled\"\n\t{\n\t\t\"111\"\n\t\t{\n\t\t\t\"size\"\t\t\"10\"\n\t\t\t\"timeupdated\"\t\t\"5\"\n\t\t\t\"manifest\"\t\t\"m1\"\n\t\t}\n\t\t\"222\"\n\t\t{\n\t\t\t\"size\"\t\t\"20\"\n\t\t}\n\t}\n\t\"WorkshopItemDetails\"\n\t{\n\t\t\"999\"\n\t\t{\n\t\t\t\"size\"\t\t\"30\"\n\t\t}\n\t}\n}\n";
        let items = parse_workshop_items(text);
        assert_eq!(items.len(), SAMPLE_COUNT);
        assert_eq!(items[0].id, "111");
        assert_eq!(items[0].bytes, SAMPLE_SMALL_BYTES);
        assert_eq!(items[0].updated_unix, SAMPLE_ITEM_UPDATED_UNIX);
        assert_eq!(items[0].manifest.as_deref(), Some("m1"));
        assert_eq!(items[1].id, "222");
        assert_eq!(items[1].bytes, SAMPLE_LARGE_BYTES);
    }

    #[test]
    fn workshop_inventory_marks_downloaded_content()
    {
        let library = env::temp_dir().join(format!(
            "sa-mod-manager-workshop-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        ));
        let workshop = library.join("steamapps").join("workshop");
        fs::create_dir_all(&workshop).fixture("create fixture");
        fs::write(
            workshop.join("appworkshop_42.acf"),
            "\"AppWorkshop\"\n{\n\t\"appid\"\t\t\"42\"\n\t\"WorkshopItemsInstalled\"\n\t{\n\t\t\"111\"\n\t\t{\n\t\t\t\"size\"\t\t\"10\"\n\t\t}\n\t\t\"222\"\n\t\t{\n\t\t\t\"size\"\t\t\"20\"\n\t\t}\n\t}\n}\n",
        )
        .fixture("write manifest");
        fs::create_dir_all(workshop.join("content").join("42").join("111"))
            .fixture("create content");
        let inventory = collect_workshop_inventory(&library, "42").fixture("inventory");
        assert_eq!(inventory.items.len(), SAMPLE_COUNT);
        assert_eq!(inventory.total_bytes, SAMPLE_TOTAL_BYTES);
        assert!(inventory.items[0].content_folder.is_some());
        assert!(inventory.items[1].content_folder.is_none());
        assert!(workshop_item_line(&inventory.items[0]).contains("downloaded"));
        fs::remove_dir_all(&library).fixture("remove fixture");
    }

    #[test]
    fn library_folders_manifest_paths_are_unescaped()
    {
        let backslash = char::from(BACKSLASH_BYTE);
        let quote = char::from(QUOTE_BYTE);
        let text = format!(
            "{quote}path{quote} {quote}C:{backslash}{backslash}Program Files (x86){backslash}{backslash}Steam{quote}
{quote}path{quote} {quote}G:{backslash}{backslash}SteamLibrary{quote}
"
        );
        let paths = parse_library_paths(&text);
        assert_eq!(paths.len(), SAMPLE_COUNT);
        assert_eq!(
            paths[0],
            PathBuf::from(format!("C:{backslash}Program Files (x86){backslash}Steam"))
        );
        assert_eq!(paths[1], PathBuf::from(format!("G:{backslash}SteamLibrary")));
        assert_eq!(
            comparable_path(&format!("F:/SteamLibrary{backslash}steamapps/")),
            "f:/steamlibrary/steamapps"
        );
    }
}
