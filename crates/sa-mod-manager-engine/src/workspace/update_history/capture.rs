//! Capturing the current library source and config as a named, content-addressed rollback point.

use super::super::content_identity::{TreeFile, tree_digest};
use super::{Path, ModVersionEntry, AppError, library_root, versions_root, fs, state_directory, safe_name, read_mod_config_json, read_import_manifest, copy_file_atomic, unix_now, write_text_atomic, read_index, write_index, collect_files_recursive, ErrorContext, sha256_file};

/// A cached name embeds this many hash characters.
pub(super) const SHORT_HASH_CHARS: usize = 8;

// scope: allow: the counter only makes generated names unique within this process and carries no other state
pub(super) static NEXT_VERSION: std::sync::atomic::AtomicU64 =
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
pub(super) fn next_key(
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
pub(super) fn snapshot_tree(
    game_root: &Path,
    source: &Path,
    target: &Path,
) -> Result<(usize, u64, String), AppError>
{
    fs::create_dir_all(target)?;
    let store = super::super::content_store::ContentStore::with_hex_names(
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
        bytes = bytes.saturating_add(length);
    }
    let count = entries.len();
    let digest = tree_digest(&mut entries);
    return Ok((count, bytes, digest));
}
