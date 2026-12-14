use crate::prelude::*;

/// A cached name embeds this many hash characters.
const SHORT_HASH_CHARS: usize = 8;
use super::content_identity::{TreeFile, tree_digest};
use super::snapshot_age::{tree_bytes, is_tree_stale};
use std::time::Duration;


/// One captured version of a mod's library source plus the config/import
/// metadata that belonged to it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ModVersionEntry
{
    pub(crate) key: String,
    pub(crate) captured_unix: u64,
    pub(crate) reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) release_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) source_tree_sha256: Option<String>,
    /// The digest of the snapshot this entry captured, computed from the
    /// per-file hashes as it was written. Restore verifies it before replacing
    /// the live source, so a damaged snapshot cannot be restored silently.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) snapshot_tree_sha256: Option<String>,
    pub(crate) files: usize,
    pub(crate) bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ModVersionIndex
{
    pub(crate) version: u32,
    pub(crate) mod_id: String,
    pub(crate) entries: Vec<ModVersionEntry>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ModRollbackReport
{
    pub(crate) mod_id: String,
    pub(crate) restored_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) captured_current: Option<String>,
    pub(crate) files: usize,
    pub(crate) bytes: u64,
}

// scope: allow: the counter only makes generated names unique within this process and carries no other state
static NEXT_VERSION: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

/// Snapshot the current library source and its config as a rollback point.
/// Returns `None` when the mod has no library source yet (a first import).
pub(crate) fn capture_current_version(
    game_root: &Path,
    mod_id: &str,
    reason: &str,
) -> Result<Option<ModVersionEntry>, AppError>
{
    let library = library_root(game_root, mod_id);
    let source = library.join("source");
    if !source.is_dir()
    {
        return Ok(None);
    }
    let versions = versions_root(game_root, mod_id);
    fs::create_dir_all(&versions)?;
    let import_json = library.join("import.json");
    let config_path = state_directory(game_root)
        .join("mods")
        .join(safe_name(mod_id))
        .join("mod.json");
    // Read the identifying metadata before naming the capture so the key can
    // carry the release version and source-tree hash.
    let release_version = config_path
        .is_file()
        .then(|| {
            read_mod_config_json(&config_path)
                .ok()
                .and_then(|config| config.release_version)
        })
        .flatten();
    let source_tree_sha256 = read_import_manifest(&import_json)
        .ok()
        .and_then(|manifest| manifest.source_tree_sha256);
    let key = next_key(
        &versions,
        release_version.as_deref(),
        source_tree_sha256.as_deref(),
    );
    let destination = versions.join(&key);
    fs::create_dir_all(&destination)?;
    let (files, bytes, snapshot_tree_sha256) =
        snapshot_tree(game_root, &source, &destination.join("source"))?;
    if import_json.is_file()
    {
        copy_file_atomic(&import_json, &destination.join("import.json"))?;
    }
    if config_path.is_file()
    {
        copy_file_atomic(&config_path, &destination.join("mod.json"))?;
    }
    let entry = ModVersionEntry {
        key,
        captured_unix: unix_now(),
        reason: reason.to_string(),
        release_version,
        source_tree_sha256,
        snapshot_tree_sha256: Some(snapshot_tree_sha256),
        files,
        bytes,
    };
    let record = serde_json::to_string_pretty(&entry)
        .map_err(|err| AppError::Tool(format!("serialize version record: {err}")))?;
    write_text_atomic(&destination.join("record.json"), &format!("{record}\n"))?;
    let mut index = read_index(game_root, mod_id)?;
    index.entries.push(entry.clone());
    write_index(game_root, &index)?;
    return Ok(Some(entry));
}

/// A captured-version key that identifies the release and source tree, e.g.
/// `1.2.0-a1b2c3d4-1766000000-0`, so history is readable and two captures of
/// different trees never share a key.
fn next_key(
    versions: &Path,
    release_version: Option<&str>,
    tree_sha256: Option<&str>,
) -> String
{
    let version = release_version
        .map(safe_name)
        .filter(|version| !version.is_empty())
        .unwrap_or_else(|| "unversioned".to_string());
    let hash = tree_sha256
        .and_then(|hash| hash.strip_prefix("sha256:"))
        .and_then(|hash| hash.get(..SHORT_HASH_CHARS))
        .unwrap_or("nohash");
    return loop
    {
        // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
        let sequence = NEXT_VERSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let key = format!("{version}-{hash}-{}-{sequence}", unix_now());
        if !versions.join(&key).exists()
        {
            break key;
        }
    };
}

/// Snapshot a directory tree through the shared content-addressed store.
///
/// Every file is hashed and stored once, then hardlinked into the snapshot, so
/// two versions that share content share one copy on disk. The snapshot never
/// hardlinks the *live* source: an in-place edit to the library source (an
/// external tool, a hand edit) must not silently rewrite captured history. If
/// the store link cannot be created, the object is copied.
fn snapshot_tree(
    game_root: &Path,
    source: &Path,
    target: &Path,
) -> Result<(usize, u64, String), AppError>
{
    fs::create_dir_all(target)?;
    let store = super::content_store::ContentStore::with_hex_names(
        state_directory(game_root).join("backup-store"),
    );
    let files = collect_files_recursive(source)?;
    let mut entries = Vec::with_capacity(files.len());
    let mut bytes = 0u64;
    for file in files
    {
        let Ok(relative) = file.strip_prefix(source) else {
            continue;
        };
        let destination = target.join(relative);
        if let Some(parent) = destination.parent()
        {
            fs::create_dir_all(parent)?;
        }
        let length = fs::metadata(&file)
            .with_context(|| format!("read metadata {}", file.display()))?
            .len();
        let sha256 = sha256_file(&file)?;
        let object = store.ensure(&file, &sha256)?;
        if fs::hard_link(&object, &destination).is_err()
        {
            copy_file_atomic(&object, &destination)?;
        }
        entries.push(TreeFile {
            path: relative.to_string_lossy().replace('\\', "/"),
            size: length,
            sha256,
        });
        bytes += length;
    }
    let count = entries.len();
    let digest = tree_digest(&mut entries);
    return Ok((count, bytes, digest));
}

fn write_index(game_root: &Path, index: &ModVersionIndex) -> Result<(), AppError>
{
    let path = index_path(game_root, &index.mod_id);
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(index)
        .map_err(|err| AppError::Tool(format!("serialize version index: {err}")))?;
    write_text_atomic(&path, &format!("{text}\n"))?;
    return Ok(());
}

pub(crate) fn list_mod_versions(
    game_root: &Path,
    mod_id: &str,
) -> Result<Vec<ModVersionEntry>, AppError>
{
    return Ok(read_index(game_root, mod_id)?.entries);
}

/// Restore one captured version. The current source is captured first as a
/// `pre-rollback` entry, so a rollback is itself reversible.
pub(crate) fn restore_mod_version(
    game_root: &Path,
    mod_id: &str,
    key: &str,
) -> Result<ModRollbackReport, AppError>
{
pub(crate)     use super::import::PendingSourceSwap;
    let index = read_index(game_root, mod_id)?;
    let entry = index
        .entries
        .iter()
        .find(|entry| entry.key == key)
        .cloned()
        .ok_or_else(|| {
            AppError::Usage(format!(
                "mod `{mod_id}` has no captured version `{key}`; run `mod versions {mod_id}`"
            ))
        })?;
    let library = library_root(game_root, mod_id);
    let source = library.join("source");
    let version_source = versions_root(game_root, mod_id)
        .join(&entry.key)
        .join("source");
    if !version_source.is_dir()
    {
        return Err(AppError::Usage(format!(
            "captured version `{key}` is missing its source at {}",
            version_source.display()
        )));
    }
    let captured_current = capture_current_version(game_root, mod_id, "pre-rollback")?;
    let staged = library.join(format!(
        ".pending-version-{}-{}",
        safe_name(mod_id),
        unix_now()
    ));
    let (files, bytes) = restore_tree(&version_source, &staged)?;
    if let Some(expected) = entry.snapshot_tree_sha256.as_deref()
    {
        let actual = hash_tree(&staged)?.tree_sha256;
        if actual != expected
        {
            let _ = fs::remove_dir_all(&staged);
            return Err(AppError::Tool(format!(
                "captured version `{key}` is damaged: its snapshot tree hash is {actual}, expected \
                 {expected}; the live source was left unchanged"
            )));
        }
    }
    let version_dir = versions_root(game_root, mod_id).join(&entry.key);
    let version_import = version_dir.join("import.json");
    let version_config = version_dir.join("mod.json");
    let config_path = state_directory(game_root)
        .join("mods")
        .join(safe_name(mod_id))
        .join("mod.json");
    // Two-phase like an import: until import.json and mod.json describe the
    // restored source, the previous source and both control files are kept,
    // and a failure puts all of them back.
    let swap = PendingSourceSwap::begin(
        &source,
        &staged,
        mod_id,
        &[library.join("import.json"), config_path.clone()],
    )?;
    let mut replaced_roots: Vec<(String, String)> = Vec::new();
    let finished = (|| -> Result<(), AppError> {
        if version_import.is_file()
        {
            copy_file_atomic(&version_import, &library.join("import.json"))?;
        }
        if version_config.is_file()
        {
            let text = fs::read_to_string(&version_config)
                .with_context(|| format!("read captured config {}", version_config.display()))?;
            let captured: serde_json::Value = serde_json::from_str(&text).map_err(|err| {
                AppError::Tool(format!("captured config {} is invalid: {err}", version_config.display()))
            })?;
            // The captured package, with the decisions made since kept.
            let restored = match fs::read_to_string(&config_path)
                .ok()
                .and_then(|current| serde_json::from_str::<serde_json::Value>(&current).ok())
            {
                Some(current) =>
                {
                    let merged = super::mod_config::merge_restored_mod_config(&current, captured);
                    replaced_roots = merged.replaced_roots;
                    merged.value
                }
                None => captured,
            };
            let text = serde_json::to_string_pretty(&restored)
                .map_err(|err| AppError::Tool(format!("serialize restored mod json: {err}")))?;
            write_text_atomic(&config_path, &format!("{text}\n"))?;
        }
        return Ok(());
    })();
    match finished
    {
        Ok(()) =>
        {
            swap.commit();
            // Each profile's switch for a root the restored version names
            // differently follows it, as an import's does.
            if let Err(err) = super::mod_config::carry_split_root_settings(game_root, mod_id, &replaced_roots)
            {
                log_warn!("could not carry profile root settings to the restored roots of {mod_id}: {err}");
            }
        }
        Err(err) => {
            if let Err(restore) = swap.abandon()
            {
                return Err(err.context(format!(
                    "the rollback failed and restoring the previous source of `{mod_id}` also failed ({restore})"
                )));
            }
            return Err(err);
        }
    }
    return Ok(ModRollbackReport {
        mod_id: mod_id.to_string(),
        restored_key: entry.key,
        captured_current: captured_current.map(|entry| entry.key),
        files,
        bytes,
    });
}

/// Materialize a captured tree as independent files. Restoring never
/// hardlinks the snapshot into the live library source: a later in-place write
/// to the live file must not change the captured version it came from.
fn restore_tree(source: &Path, target: &Path) -> Result<(usize, u64), AppError>
{
    fs::create_dir_all(target)?;
    let files = collect_files_recursive(source)?;
    let mut count = 0usize;
    let mut bytes = 0u64;
    for file in files
    {
        let Ok(relative) = file.strip_prefix(source) else {
            continue;
        };
        let destination = target.join(relative);
        if let Some(parent) = destination.parent()
        {
            fs::create_dir_all(parent)?;
        }
        let length = fs::metadata(&file)
            .with_context(|| format!("read metadata {}", file.display()))?
            .len();
        copy_file_atomic(&file, &destination)?;
        count += 1;
        bytes += length;
    }
    return Ok((count, bytes));
}

fn directory_bytes(path: &Path) -> u64
{
    return collect_files_recursive(path)
        .unwrap_or_default()
        .iter()
        .filter_map(|file| fs::metadata(file).ok())
        .map(|metadata| metadata.len())
        .sum();
}

/// Captured version keys still referenced by a retained update batch. Pruning
/// one of these would make a later batch rollback unavailable.
fn protected_captured_keys(game_root: &Path, mod_id: &str) -> BTreeSet<String>
{
    let mut keys = BTreeSet::new();
    let batches = state_directory(game_root).join("update").join("batches");
    let Ok(entries) = fs::read_dir(&batches) else {
        return keys;
    };
    for entry in entries.flatten()
    {
        let Ok(text) = fs::read_to_string(entry.path()) else {
            continue;
        };
        let Ok(batch) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let Some(items) = batch.get("items").and_then(serde_json::Value::as_array) else {
            continue;
        };
        for item in items
        {
            if item.get("mod_id").and_then(serde_json::Value::as_str) != Some(mod_id)
            {
                continue;
            }
            if let Some(key) = item.get("captured_key").and_then(serde_json::Value::as_str)
            {
                keys.insert(key.to_string());
            }
        }
    }
    return keys;
}

fn library_root(game_root: &Path, mod_id: &str) -> PathBuf
{
    return state_directory(game_root)
        .join("library")
        .join(safe_name(mod_id));
}

fn versions_root(game_root: &Path, mod_id: &str) -> PathBuf
{
    return library_root(game_root, mod_id).join("versions");
}

fn index_path(game_root: &Path, mod_id: &str) -> PathBuf
{
    return versions_root(game_root, mod_id).join("index.json");
}

fn read_index(game_root: &Path, mod_id: &str) -> Result<ModVersionIndex, AppError>
{
    let path = index_path(game_root, mod_id);
    if !path.is_file()
    {
        return Ok(ModVersionIndex {
            version: 1,
            mod_id: mod_id.to_string(),
            entries: Vec::new(),
        });
    }
    let text = read_capped(&path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read version index {}", path.display()))?;
    return serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid version index {}: {err}", path.display())));
}

/// Keep the newest `keep` captured versions per mod; older version directories
/// go to the manager trash (never deleted outright). `dry_run` reports only.
/// A version directory with no index entry is an orphan after one day.
const ORPHAN_AGE: Duration = Duration::from_secs(24 * 60 * 60);
