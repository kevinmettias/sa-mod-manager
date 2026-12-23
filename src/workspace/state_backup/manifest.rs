//! The snapshot manifest: its format, reading, writing, and the entry a listing shows for it.

use super::{Serialize, Deserialize, Path, AppError, write_text_atomic, StateBackupTarget, list_state_backups, snapshot_directory, StateBackupEntry, ErrorContext, read_capped};

pub(super) const MANIFEST_VERSION: u32 = 1;

pub(super) const MANIFEST_MAX_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct StateBackupFile
{
    pub(super) scope: String,
    pub(super) path: String,
    pub(super) sha256: String,
    pub(super) size: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct StateBackupManifest
{
    pub(super) version: u32,
    pub(super) id: String,
    pub(super) scope: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) game_root: Option<String>,
    pub(super) reason: String,
    pub(super) created_unix: u64,
    pub(super) trigger: String,
    pub(super) in_progress: bool,
    #[serde(default)]
    pub(super) files: Vec<StateBackupFile>,
    #[serde(default)]
    pub(super) digest: String,
}

pub(super) fn write_manifest(
    directory: &Path,
    manifest: &StateBackupManifest,
) -> Result<(), AppError>
{
    let text = serde_json::to_string_pretty(manifest)
        .map_err(|err| AppError::Tool(format!("serialize state backup manifest: {err}")))?;
    write_text_atomic(&directory.join("manifest.json"), &format!("{text}\n"))?;
    return Ok(());
}

pub(super) fn latest_complete_manifest(
    target: StateBackupTarget<'_>,
) -> Result<Option<StateBackupManifest>, AppError>
{
    let mut latest: Option<StateBackupManifest> = None;
    for entry in list_state_backups(target)?
    {
        if entry.in_progress || entry.error.is_some()
        {
            continue;
        }
        let snapshot_directory_value_2 = snapshot_directory(target, &entry.id);
        if let Ok(manifest) = read_manifest(&snapshot_directory_value_2)
            && latest.as_ref().map(|current| manifest.id > current.id).unwrap_or(true)
        {
            latest = Some(manifest);
        }
    }
    return Ok(latest);
}

pub(super) fn entry_from_manifest(manifest: &StateBackupManifest) -> StateBackupEntry
{
    return StateBackupEntry {
        id: manifest.id.clone(),
        scope: manifest.scope.clone(),
        game_root: manifest.game_root.clone(),
        reason: manifest.reason.clone(),
        created_unix: manifest.created_unix,
        trigger: manifest.trigger.clone(),
        in_progress: manifest.in_progress,
        files: manifest.files.len(),
        bytes: manifest.files.iter().map(|file| file.size).sum(),
        digest: Some(manifest.digest.clone()).filter(|digest| !digest.is_empty()),
        error: None,
    };
}

pub(super) fn read_manifest(directory: &Path) -> Result<StateBackupManifest, AppError>
{
    let path = directory.join("manifest.json");
    let text = read_capped(&path, MANIFEST_MAX_BYTES)
        .with_context(|| format!("read state backup manifest {}", path.display()))?;
    let manifest: StateBackupManifest = serde_json::from_str(&text).map_err(|err| {
        AppError::Usage(format!(
            "invalid state backup manifest {}: {err}",
            path.display()
        ))
    })?;
    if manifest.version != MANIFEST_VERSION
    {
        return Err(AppError::Usage(format!(
            "state backup {} uses unsupported version {}",
            path.display(),
            manifest.version
        )));
    }
    let mut seen: std::collections::BTreeSet<(&str, &str)> = std::collections::BTreeSet::new();
    for file in &manifest.files
    {
        if !seen.insert((file.scope.as_str(), file.path.as_str()))
        {
            return Err(AppError::Usage(format!(
                "state backup {} declares entry {} `{}` more than once",
                path.display(),
                file.scope,
                file.path
            )));
        }
    }
    return Ok(manifest);
}
