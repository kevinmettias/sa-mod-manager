//! Every Steam library the client knows, and the supported installs in each.

use crate::prelude::{PathBuf, Serialize};
use std::fs;
use super::{steam_client_roots, steam_library_root_for_game, is_same_path, comparable_path};

/// Every Steam library root the client knows: the libraries listed in the
/// Steam client's `libraryfolders.vdf`, plus the libraries registered installs
/// already live in. The client stays the authority for which libraries exist.
pub(crate) fn collect_steam_library_roots(registered_roots: &[PathBuf]) -> Vec<PathBuf>
{
    return collect_steam_library_roots_with(registered_roots, &steam_client_roots());
}

pub(super) fn collect_steam_library_roots_with(registered_roots: &[PathBuf], clients: &[PathBuf]) -> Vec<PathBuf>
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
pub(super) fn parse_library_paths(text: &str) -> Vec<PathBuf>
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

#[derive(Clone, Debug, Serialize)]
pub struct SteamLibraryInstall
{
    pub display_name: String,
    pub adapter: String,
    pub root: String,
    pub registered: bool,
}

/// The folder of each Steam library that the games lie in.
pub fn steam_game_folders(registered_roots: &[PathBuf]) -> Vec<PathBuf>
{
    return collect_steam_library_roots(registered_roots)
        .into_iter()
        .map(|library| return library.join("steamapps").join("common"))
        .filter(|folder| return folder.is_dir())
        .collect();
}

#[derive(Clone, Debug, Serialize)]
pub struct SteamLibraryInventory
{
    pub path: String,
    pub installs: Vec<SteamLibraryInstall>,
}

/// Supported game installs found in each Steam library, marking the ones the
/// manager already knows. Read-only: registration stays an explicit command.
pub fn collect_steam_library_inventory(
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

/// Text rendering for `steam libraries`; the CLI handles only JSON.
pub fn render_steam_libraries(inventory: &[SteamLibraryInventory]) -> String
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
