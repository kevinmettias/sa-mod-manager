//! The bootstrap-status report: every recorded install and whether its files still hold the bytes it wrote.

use crate::prelude::Path;
use crate::prelude::PathBuf;
use crate::prelude::Serialize;
use crate::prelude::fs;
use crate::prelude::sha256_file;
use crate::prelude::state_directory;
use super::{BootstrapManifest, BootstrapState, BootstrapManifestFile};

/// Read every bootstrap install manifest and verify its recorded files. Used by
/// `bootstrap-status` and by doctor; never writes.
pub(crate) fn collect_bootstrap_installs(game_root: &Path) -> Vec<BootstrapInstallStatus>
{
    let folder = state_directory(game_root).join("bootstrap-installs");
    let Ok(entries) = fs::read_dir(&folder) else
    {
        return Vec::new();
    };
    let mut statuses = Vec::new();
    for entry in entries.flatten()
    {
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("json")
        {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else
        {
            continue;
        };
        let Ok(manifest) = serde_json::from_str::<BootstrapManifest>(&text) else
        {
            continue;
        };
        let mut files = Vec::new();
        let mut changed = 0usize;
        let mut missing = 0usize;
        for file in &manifest.files
        {
            let destination = PathBuf::from(&file.destination);
            let state = installed_file_state(file, &destination);
            match state.as_str()
            {
                "changed" => changed = changed.saturating_add(1),
                "missing" => missing = missing.saturating_add(1),
                _ =>
                {}
            }
            files.push(BootstrapInstalledFile {
                destination: file.destination.clone(),
                state,
            });
        }
        statuses.push(BootstrapInstallStatus {
            mod_id: manifest.mod_id,
            installed_unix: manifest.installed_unix,
            in_progress: manifest.in_progress,
            state: BootstrapState::from_in_progress(manifest.in_progress)
                .as_str()
                .to_string(),
            files,
            changed,
            missing,
        });
    }
    statuses.sort_by(|left, right| left.mod_id.cmp(&right.mod_id));
    return statuses;
}

pub(super) fn installed_file_state(file: &BootstrapManifestFile, destination: &Path) -> String
{
    if !destination.exists()
    {
        return "missing".to_string();
    }
    let Some(expected) = &file.sha256 else
    {
        return "unchanged".to_string();
    };
    return match sha256_file(destination)
    {
        Ok(actual) if &actual == expected => "unchanged".to_string(),
        Ok(_) => "changed".to_string(),
        Err(_) => "missing".to_string(),
    };
}

/// Health of one recorded bootstrap install: whether its files are still the
/// bytes it wrote, missing, or changed by something else.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct BootstrapInstallStatus
{
    pub(crate) mod_id: String,
    pub(crate) installed_unix: u64,
    /// The install never completed; `bootstrap-uninstall` restores what it
    /// can and clears the record.
    pub(crate) in_progress: bool,
    /// `installing` or `installed`; the same fact as `in_progress`, named.
    pub(crate) state: String,
    pub(crate) files: Vec<BootstrapInstalledFile>,
    pub(crate) changed: usize,
    pub(crate) missing: usize,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct BootstrapInstalledFile
{
    pub(crate) destination: String,
    /// `unchanged`, `changed` or `missing`.
    pub(crate) state: String,
}
