//! Bootstrap loaders, root ASI plugins, CLEO files and directly changed game files that adoption lists but never adopts.

use super::{Path, inspect_infrastructure, fs, collect_files_recursive, DirectChange, UNIX_EPOCH};

pub(super) struct BootstrapInventory
{
    pub(super) bootstrap: Vec<String>,
    pub(super) root_asis: Vec<String>,
}

pub(super) const BOOTSTRAP_ASIS: [&str; 4] = [
    "cleo.asi",
    "modloader.asi",
    "_nodep.asi",
    "crashinfo.sa.asi",
];

pub(super) fn bootstrap_and_root_asis(game_root: &Path) -> BootstrapInventory
{
    let mut bootstrap = Vec::new();
    for item in inspect_infrastructure(game_root)
        .into_iter()
        .filter(|item| item.present)
    {
        bootstrap.push(format!("{} ({})", item.label, item.relative));
    }
    if game_root.join("modloader").join("_ESSENTIALS").is_dir()
    {
        bootstrap.push("modloader/_ESSENTIALS".to_string());
    }
    let mut root_asis = Vec::new();
    if let Ok(entries) = fs::read_dir(game_root)
    {
        for entry in entries.filter_map(|entry| entry.ok())
        {
            let name = entry.file_name().to_string_lossy().to_string();
            let lower = name.to_ascii_lowercase();
            if lower.ends_with(".asi") && !BOOTSTRAP_ASIS.contains(&lower.as_str())
            {
                root_asis.push(name);
            }
        }
    }
    root_asis.sort();
    return BootstrapInventory { bootstrap, root_asis };
}

pub(super) fn count_files(root: &Path) -> usize
{
    return collect_files_recursive(root)
        .map(|files| files.len())
        .unwrap_or(0);
}

pub(super) const DIRECT_PATHS: [&str; 7] = [
    "models/player.img",
    "models/gta3.img",
    "models/gta_int.img",
    "anim/ped.ifp",
    "text/american.gxt",
    "data/clothes.dat",
    "data/shopping.dat",
];

pub(super) fn direct_changes(game_root: &Path) -> Vec<DirectChange>
{
    let mut changes = Vec::new();
    for relative in DIRECT_PATHS
    {
        let path = game_root.join(relative);
        let Ok(metadata) = fs::metadata(&path) else {
            continue;
        };
        if !metadata.is_file()
        {
            continue;
        }
        changes.push(DirectChange {
            path: relative.to_string(),
            bytes: metadata.len(),
            mtime_unix: metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs())
                .unwrap_or(0),
        });
    }
    return changes;
}
