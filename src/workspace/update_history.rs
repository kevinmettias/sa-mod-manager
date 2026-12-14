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

pub(crate) fn prune_versions(
    game_root: &Path,
    keep: usize,
    dry_run: DryRun,
) -> Result<(usize, u64), AppError>
{
    let dry_run = dry_run.is_check();
    let library = state_directory(game_root).join("library");
    let Ok(entries) = fs::read_dir(&library) else {
        return Ok((0, 0));
    };
    let mut removed = 0usize;
    let mut bytes = 0u64;
    for entry in entries.flatten()
    {
        let index_path = entry.path().join("versions").join("index.json");
        if !index_path.is_file()
        {
            continue;
        }
        let mod_id = entry.file_name().to_string_lossy().to_string();
        let mut index = read_index(game_root, &mod_id)?;
        let versions = versions_root(game_root, &mod_id);
        // A crash between moving a version directory to trash and rewriting
        // the index leaves an entry whose source is gone. Reconcile first, so
        // the listed history never promises a rollback target that cannot be
        // restored.
        let recorded = index.entries.len();
        index
            .entries
            .retain(|entry| versions.join(&entry.key).is_dir());
        if index.entries.len() != recorded
        {
            log_warn!(
                "dropped {} version index entr(ies) whose directory is gone for {mod_id}",
                recorded - index.entries.len()
            );
            write_index(game_root, &index)?;
        }
        // Directories with no index entry are captures interrupted before the
        // index update. Keep fresh ones for a live writer; trash old ones.
        let indexed: BTreeSet<String> = index
            .entries
            .iter()
            .map(|entry| entry.key.clone())
            .collect();
        let orphan_dirs = orphan_version_dirs(&versions, &indexed);
        for path in &orphan_dirs
        {
            bytes += tree_bytes(path);
        }
        if dry_run
        {
            removed += orphan_dirs.len();
        }
        else
        {
            for path in orphan_dirs
            {
                super::trash::move_paths_to_trash(
                    game_root,
                    "update-version",
                    &[path],
                )?;
                removed += 1;
            }
        }
        let protected = protected_captured_keys(game_root, &mod_id);
        index.entries.sort_by_key(|entry| entry.captured_unix);
        let removable: Vec<&ModVersionEntry> = index
            .entries
            .iter()
            .filter(|entry| !protected.contains(&entry.key))
            .collect();
        let remove_count = removable.len().saturating_sub(keep);
        if remove_count == 0
        {
            continue;
        }
        if dry_run
        {
            bytes += dry_run_removed_bytes(&versions, &removable[..remove_count]);
            removed += remove_count;
            continue;
        }
        let remove_keys: Vec<String> = removable
            .iter()
            .take(remove_count)
            .map(|entry| entry.key.clone())
            .collect();
        for key in remove_keys
        {
            remove_version_entry(
                game_root,
                VersionTarget {
                    versions: &versions,
                    key: &key,
                },
                &mut index,
                &mut bytes,
            )?;
            removed += 1;
        }
    }
    return Ok((removed, bytes));
}

/// Version directories the index no longer names and that have gone stale.
fn orphan_version_dirs(versions: &Path, indexed: &BTreeSet<String>) -> Vec<PathBuf>
{
    let Ok(entries) = fs::read_dir(versions) else {
        return Vec::new();
    };
    let mut orphans = Vec::new();
    for entry in entries.flatten()
    {
        let path = entry.path();
        if !path.is_dir()
        {
            continue;
        }
        let key = entry.file_name().to_string_lossy().to_string();
        if indexed.contains(&key) || !is_tree_stale(&path, ORPHAN_AGE)
        {
            continue;
        }
        orphans.push(path);
    }
    return orphans;
}

/// The version store and key a removal targets.
struct VersionTarget<'a>
{
    versions: &'a Path,
    key: &'a str,
}

/// The bytes a dry-run prune would free for the given entries.
fn dry_run_removed_bytes(versions: &Path, entries: &[&ModVersionEntry]) -> u64
{
    let mut bytes = 0u64;
    for entry in entries
    {
        let directory = versions.join(&entry.key);
        if directory.exists()
        {
            bytes += directory_bytes(&directory);
        }
    }
    return bytes;
}

/// Trash one version directory and drop it from the index.
fn remove_version_entry(
    game_root: &Path,
    target: VersionTarget<'_>,
    index: &mut ModVersionIndex,
    bytes: &mut u64,
) -> Result<(), AppError>
{
    let VersionTarget { versions, key } = target;
    let directory = versions.join(key);
    if directory.exists()
    {
        *bytes += directory_bytes(&directory);
        super::trash::move_paths_to_trash(game_root, "update-version", &[directory])?;
    }
    // Persist each removal: an interruption then loses at most the one entry,
    // and the reconcile above finishes it on the next run.
    index.entries.retain(|entry| entry.key != key);
    write_index(game_root, index)?;
    return Ok(());
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the retained versions under judgment are what these name.
    const SAMPLE_VERSION_COUNT: usize = 2;
    const SAMPLE_PAYLOAD_BYTES: usize = 2 * 1024 * 1024;
    const SAMPLE_BYTE_MODULUS: usize = 251;
    const SAMPLE_AGE_SECS: u64 = 2 * 24 * 60 * 60;
    const SAMPLE_KEEP: usize = 10;

    // scope: allow: the counter only makes generated names unique within this process and carries no other state
    static NEXT_FIXTURE: std::sync::atomic::AtomicU64 =
        std::sync::atomic::AtomicU64::new(0);

    #[test]
    fn captures_and_restores_a_version()
    {
        let root = fixture();
        let captured = capture_current_version(&root, "m", "pre-import")
            .fixture("capture")
            .fixture("entry");
        assert_eq!(captured.release_version.as_deref(), Some("1.0")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert_eq!(captured.files, 1);
        fs::write(
            library_root(&root, "m").join("source").join("data").join("a.dat"),
            b"two",
        )
        .fixture("edit current");
        let report = restore_mod_version(&root, "m", &captured.key).fixture("restore");
        assert_eq!(report.restored_key, captured.key);
        assert!(report.captured_current.is_some());
        assert_eq!(
            fs::read_to_string(
                library_root(&root, "m")
                    .join("source")
                    .join("data")
                    .join("a.dat")
            )
            .fixture("read restored"),
            "one"
        );
        let config = read_mod_config_json(
            &state_directory(&root).join("mods").join("m").join("mod.json"),
        )
        .fixture("read config");
        assert_eq!(config.release_version.as_deref(), Some("1.0")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        let versions = list_mod_versions(&root, "m").fixture("list");
        assert!(versions.len() >= SAMPLE_VERSION_COUNT);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn restoring_a_version_keeps_the_users_later_decisions()
    {
        // A rollback restores the captured package (source, roots, release
        // version) but replaced mod.json wholesale, dropping decisions made
        // since: an approved review blocked again, a confirmed update source
        // vanished from update checks. Import keeps these; so must a rollback.
        let root = fixture();
        let captured = capture_current_version(&root, "m", "pre-import")
            .fixture("capture")
            .fixture("entry");
        let config_path = state_directory(&root).join("mods").join("m").join("mod.json");
        let mut current: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&config_path).fixture("read")).fixture("parse");
        current["review"] = serde_json::json!("approved");
        current["update_source"] = serde_json::json!({"kind": "manual", "confirmed": true});
        current["release_version"] = serde_json::json!("2.0");
        fs::write(&config_path, current.to_string()).fixture("write later decisions");

        restore_mod_version(&root, "m", &captured.key).fixture("restore");

        let restored: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&config_path).fixture("read")).fixture("parse");
        assert_eq!(restored["release_version"], "1.0", "the captured version comes back"); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert_eq!(restored["review"], "approved", "the approval made since is kept");
        assert_eq!(
            restored["update_source"]["kind"], "manual",
            "the update source confirmed since is kept"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn captured_and_restored_files_are_independent_of_live_writes()
    {
        let root = fixture();
        let live = library_root(&root, "m")
            .join("source")
            .join("data")
            .join("big.bin");
        // Large enough that the old clone path would have hardlinked the live
        // source into the captured version.
        let payload: Vec<u8> = (0..SAMPLE_PAYLOAD_BYTES)
            .map(|index| (index % SAMPLE_BYTE_MODULUS) as u8)
            .collect();
        fs::write(&live, &payload).fixture("write big source");
        let captured = capture_current_version(&root, "m", "pre-update")
            .fixture("capture")
            .fixture("entry");
        let version_file = versions_root(&root, "m")
            .join(&captured.key)
            .join("source")
            .join("data")
            .join("big.bin");
        assert_eq!(fs::read(&version_file).fixture("read version"), payload);

        // An in-place edit of the live source must not rewrite history.
        fs::write(&live, b"edited live").fixture("edit live");
        assert_eq!(
            fs::read(&version_file).fixture("read version after live edit"),
            payload
        );

        // Restoring must also leave the live copy independent: a later write to
        // it must not reach the captured version through a shared inode.
        restore_mod_version(&root, "m", &captured.key).fixture("restore");
        assert_eq!(fs::read(&live).fixture("read restored"), payload);
        fs::write(&live, b"edited after restore").fixture("edit restored");
        assert_eq!(
            fs::read(&version_file).fixture("read version after restore edit"),
            payload
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn pruning_trashes_an_old_orphan_snapshot_directory()
    {
        let root = fixture();
        let captured = capture_current_version(&root, "m", "pre-update")
            .fixture("capture")
            .fixture("entry");
        let versions = versions_root(&root, "m");
        let orphan = versions.join("orphan-capture");
        fs::create_dir_all(orphan.join("source")).fixture("orphan dir");
        let file = orphan.join("source").join("partial.bin");
        fs::write(&file, b"partial").fixture("orphan file");
        fs::File::options()
            .write(true)
            .open(&file)
            .fixture("open orphan")
            .set_modified(
                std::time::SystemTime::now()
                    - std::time::Duration::from_secs(SAMPLE_AGE_SECS),
            )
            .fixture("age orphan");
        let (removed, _bytes) = prune_versions(&root, SAMPLE_KEEP, DryRun::Apply).fixture("prune");
        assert_eq!(removed, 1, "the orphan is removed");
        assert!(!orphan.exists());
        assert!(
            versions.join(&captured.key).join("source").is_dir(),
            "the indexed version is kept"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn pruning_reconciles_a_version_whose_directory_is_gone()
    {
        let root = fixture();
        let captured = capture_current_version(&root, "m", "pre-update")
            .fixture("capture")
            .fixture("entry");
        // An interrupted prune moved the directory but did not rewrite the
        // index; the entry must not survive as an unrestorable promise.
        let directory = versions_root(&root, "m").join(&captured.key);
        fs::rename(&directory, root.join("moved-version")).fixture("simulate move");
        let (removed, _bytes) = prune_versions(&root, SAMPLE_KEEP, DryRun::Apply).fixture("prune");
        assert_eq!(removed, 0, "nothing is above the retention count");
        let versions = list_mod_versions(&root, "m").fixture("list");
        assert!(
            versions.iter().all(|entry| entry.key != captured.key),
            "the index no longer names a missing version"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_damaged_snapshot_refuses_the_rollback_and_leaves_live_untouched()
    {
        let root = fixture();
        let captured = capture_current_version(&root, "m", "pre-update")
            .fixture("capture")
            .fixture("entry");
        let live = library_root(&root, "m").join("source").join("data").join("a.dat");
        fs::write(&live, b"current work").fixture("edit live");
        let version_file = versions_root(&root, "m")
            .join(&captured.key)
            .join("source")
            .join("data")
            .join("a.dat");
        fs::write(&version_file, b"damaged").fixture("damage snapshot");
        let error = restore_mod_version(&root, "m", &captured.key)
            .expect_err("a damaged snapshot must not be restored");
        assert!(format!("{error}").contains("is damaged"), "{error}");
        assert_eq!(
            fs::read(&live).fixture("read live"),
            b"current work",
            "the live source is unchanged when the snapshot fails verification"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn captured_version_keys_include_release_and_tree_hash()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-history-key-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let library = library_root(&root, "m");
        fs::create_dir_all(library.join("source")).fixture("source");
        fs::write(library.join("source").join("file.asi"), b"x").fixture("file");
        fs::write(
            library.join("import.json"),
            r#"{"version":1,"id":"m","package":"x","file_count":1,"total_bytes":1,"source_tree_sha256":"sha256:abcdef0123456789"}"#,
        )
        .fixture("manifest");
        let config = state_directory(&root).join("mods").join("m").join("mod.json");
        fs::create_dir_all(config.parent().fixture("config parent")).fixture("mods");
        fs::write(
            &config,
            r#"{"version":1,"id":"m","package":"x","enabled":true,"release_version":"1.2.0"}"#,
        )
        .fixture("config");
        let entry = capture_current_version(&root, "m", "test")
            .fixture("capture")
            .fixture("entry");
        assert!(
            entry.key.starts_with("1.2.0-abcdef01-"),
            "key was {}",
            entry.key
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_first_import_has_nothing_to_capture()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-history-empty-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        assert!(capture_current_version(&root, "missing", "pre-import")
            .fixture("capture")
            .is_none());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn fixture() -> PathBuf
    {
        let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-history-{}-{}-{}",
            std::process::id(),
            unix_now(),
            unique
        ));
        let library = library_root(&root, "m");
        fs::create_dir_all(library.join("source").join("data")).fixture("create source");
        fs::write(library.join("source").join("data").join("a.dat"), b"one")
            .fixture("write source");
        fs::write(
            library.join("import.json"),
            r#"{"version":1,"id":"m","package":"x","file_count":1,"total_bytes":3,"source_tree_sha256":"sha256:aaa"}"#,
        )
        .fixture("write import");
        let config = state_directory(&root).join("mods").join("m").join("mod.json");
        fs::create_dir_all(config.parent().fixture("config parent")).fixture("create config dir");
        fs::write(
            &config,
            r#"{"version":1,"id":"m","package":"x","enabled":true,"install_roots":[],"release_version":"1.0"}"#,
        )
        .fixture("write config");
        return root;
    }
}
