//! Bootstrap loaders, root ASI plugins, CLEO files and directly changed game files that adoption lists but never adopts.

use super::{Path, inspect_infrastructure, fs, collect_files_recursive, DirectChange, UNIX_EPOCH};
use crate::capabilities::package_store::AdoptSpec;

pub(super) struct BootstrapInventory
{
    pub(super) bootstrap: Vec<String>,
    pub(super) root_asis: Vec<String>,
}

pub(super) fn bootstrap_and_root_asis(
    game_root: &Path,
    spec: Option<&AdoptSpec>,
) -> BootstrapInventory
{
    let mut bootstrap = Vec::new();
    for item in inspect_infrastructure(game_root)
        .into_iter()
        .filter(|item| item.present)
    {
        bootstrap.push(format!("{} ({})", item.label, item.relative));
    }
    if let Some(spec) = spec
    {
        for folder in &spec.bootstrap_folders
        {
            if game_root.join(folder).is_dir()
            {
                bootstrap.push(folder.clone());
            }
        }
    }
    let runtime_files: &[String] = spec
        .map(|spec| spec.runtime_files.as_slice())
        .unwrap_or(&[]);
    let mut root_asis = Vec::new();
    if let Ok(entries) = fs::read_dir(game_root)
    {
        for entry in entries.filter_map(|entry| entry.ok())
        {
            let name = entry.file_name().to_string_lossy().to_string();
            let lower = name.to_ascii_lowercase();
            if crate::parsing::component_rule_matches(&lower, &crate::prelude::Component::ASI)
                && !runtime_files.contains(&lower)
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

pub(super) fn direct_changes(game_root: &Path, spec: Option<&AdoptSpec>) -> Vec<DirectChange>
{
    let Some(spec) = spec else
    {
        return Vec::new();
    };
    let mut changes = Vec::new();
    for relative in &spec.direct_paths
    {
        let path = game_root.join(relative);
        let Ok(metadata) = fs::metadata(&path) else
        {
            continue;
        };
        if !metadata.is_file()
        {
            continue;
        }
        changes.push(DirectChange {
            path: relative.clone(),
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
