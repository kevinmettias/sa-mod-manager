//! Inventory of registered local packages: recorded and current counts, file drift and profile membership.

use crate::prelude::{AppError, BTreeMap, ProfileJson, read_profile_json, state_directory};
use serde::Serialize;
use std::fs;
use std::path::Path;
use super::{LocalPackageDrift, folder_file_totals, fingerprint_drift, folder_fingerprints};

/// One registered in-place package — a `dev-link` working folder or an adopted
/// live folder — with its current state, for the development loop's inventory.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct LocalPackageStatus
{
    pub(crate) id: String,
    /// `dev` for a working folder, `adopt` for a live folder adopted in place.
    pub(crate) kind: String,
    pub(crate) source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) target: Option<String>,
    pub(crate) source_exists: bool,
    /// Counts recorded at link/adopt time.
    pub(crate) recorded_files: usize,
    pub(crate) recorded_bytes: u64,
    /// Counts now, so a working folder edited since the link shows the drift.
    pub(crate) current_files: usize,
    pub(crate) current_bytes: u64,
    /// File-level difference from the fingerprints recorded at link time, when
    /// the manifest has them and the source still exists.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) drift: Option<LocalPackageDrift>,
    pub(crate) in_profile: bool,
    pub(crate) enabled: bool,
}

pub(crate) fn collect_local_packages(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<LocalPackageStatus>, AppError>
{
    let state = state_directory(game_root);
    let profile = read_profile_json(&state.join("profiles").join(format!("{profile_name}.json")))?;
    let mut statuses = Vec::new();
    let Ok(entries) = fs::read_dir(state.join("local-packages")) else {
        return Ok(statuses);
    };
    for entry in entries
    {
        let Ok(entry) = entry else {
            continue;
        };
        let manifest_path = entry.path().join("manifest.json");
        let Ok(text) = fs::read_to_string(&manifest_path) else {
            continue;
        };
        let Ok(manifest) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let local_package_status_value = local_package_status(&manifest, &state, &profile);
        statuses.push(local_package_status_value);
    }
    statuses.sort_by(|left, right| left.id.cmp(&right.id));
    return Ok(statuses);
}

pub(super) fn local_package_status(
    manifest: &serde_json::Value,
    state: &Path,
    profile: &ProfileJson,
) -> LocalPackageStatus
{
    let id = manifest_string_field(manifest, "id");
    let source = manifest_string_field(manifest, "source");
    // A dev link records its target; an adopted live folder keeps it in the
    // mod config's first install root instead.
    let target = manifest
        .get("target")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string)
        .or_else(|| config_install_target(state, &id));
    let kind = manifest
        .get("kind")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("adopt")
        .to_string();
    let source_path = Path::new(&source);
    let source_exists = source_path.is_dir();
    let totals = folder_file_totals(source_path);
    let current_files = totals.files;
    let current_bytes = totals.bytes;
    let drift = if source_exists
    {
        manifest
            .get("fingerprints")
            .and_then(serde_json::Value::as_object)
            .map(|recorded| {
                let recorded: BTreeMap<String, String> = recorded
                    .iter()
                    .filter_map(|(path, value)| {
                        value
                            .as_str()
                            .map(|value| (path.clone(), value.to_string()))
                    })
                    .collect();
                return fingerprint_drift(&recorded, &folder_fingerprints(source_path));
            })
    }
    else
    {
        None
    };
    let entry = profile.mods.iter().find(|entry| entry.id == id);
    return LocalPackageStatus {
        id,
        kind,
        source,
        target,
        source_exists,
        recorded_files: manifest
            .get("files")
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| usize::try_from(value).ok())
            .unwrap_or(0),
        recorded_bytes: manifest
            .get("bytes")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0),
        current_files,
        current_bytes,
        drift,
        in_profile: entry.is_some(),
        enabled: entry.map(|entry| entry.enabled).unwrap_or(false),
    };
}

pub(super) fn manifest_string_field(manifest: &serde_json::Value, key: &str) -> String
{
    return manifest
        .get(key)
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_string();
}

pub(super) fn config_install_target(state: &Path, id: &str) -> Option<String>
{
    let path = state.join("mods").join(id).join("mod.json");
    let text = fs::read_to_string(path).ok()?;
    let document: serde_json::Value = serde_json::from_str(&text).ok()?;
    return document
        .get("install_roots")
        .and_then(serde_json::Value::as_array)
        .and_then(|roots| roots.first())
        .and_then(|root| root.get("target"))
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
}
