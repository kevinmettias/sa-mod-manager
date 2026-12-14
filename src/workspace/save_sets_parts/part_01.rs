use crate::prelude::*;
use super::save_inspect::{SaveMetadata, inspect_save_metadata};
use super::snapshot_age::{tree_bytes, is_tree_stale};


/// A save set is an independently managed save progression. It is deliberately
/// not tied to a mod profile: several profiles may bind the same set, and one
/// profile may switch between sets.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct SaveSetMeta
{
    pub(crate) version: u32,
    pub(crate) name: String,
    pub(crate) created_unix: u64,
    pub(crate) updated_unix: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) description: Option<String>,
    pub(crate) origin: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SaveFileManifest
{
    /// Forward-slash path relative to the save root.
    pub(crate) path: String,
    pub(crate) sha256: String,
    pub(crate) bytes: u64,
}

/// An external artifact (input recording, machine state, transcript) linked to
/// a save revision. The path stays where its owning tool keeps it; the hash
/// makes the reference verifiable.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct LinkedArtifact
{
    pub(crate) provider: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) format: Option<String>,
    /// Whether the artifact passed its provider's format validation. Absent on
    /// links recorded before validation existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) format_valid: Option<bool>,
    /// Validation notes, including the explicit statement that an opaque
    /// artifact was hashed but not interpreted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) format_notes: Vec<String>,
    /// Core/image/configuration context supplied beside an emulator state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) emulator_context: Option<super::artifact_inspect::EmulatorContext>,
    pub(crate) path: String,
    pub(crate) sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub(crate) struct SaveRootManifest
{
    pub(crate) label: String,
    pub(crate) files: Vec<SaveFileManifest>,
    pub(crate) total_bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct SaveSetRevision
{
    pub(crate) id: String,
    pub(crate) captured_unix: u64,
    pub(crate) reason: String,
    /// `live`, `empty`, `branch`, `external`, `session` or `recovered`.
    pub(crate) source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) parent: Option<String>,
    /// A user milestone, for example "Before Mission 12".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) label: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) tags: Vec<String>,
    /// What produced this revision: `save-file` for a live file capture, or a
    /// future provider such as `runtime`, `emulator`, `input-lab` or `xvpe`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) capture_provider: Option<String>,
    /// Provider-specific format (for example a runtime checkpoint layout).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) capture_format: Option<String>,
    /// External experiment artifacts linked to this revision (for example an
    /// Input Lab recording), identified by provider, format and content hash.
    /// The manager records provenance but does not copy the artifact.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) linked_artifacts: Vec<LinkedArtifact>,
    /// Semantic fields read from a checksum-valid GTA SA save at capture time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) save_metadata: Option<SaveMetadata>,
    pub(crate) roots: Vec<SaveRootManifest>,
    pub(crate) file_count: usize,
    pub(crate) total_bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub(crate) struct SaveSetIndex
{
    pub(crate) version: u32,
    pub(crate) name: String,
    pub(crate) revisions: Vec<SaveSetRevision>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) active: Option<String>,
    /// The live save roots as this manager left them after the last managed
    /// session; used to detect changes made outside the manager.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) last_live: Option<Vec<SaveRootManifest>>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveSetSummary
{
    pub(crate) name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) description: Option<String>,
    pub(crate) revisions: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) active: Option<String>,
    pub(crate) updated_unix: u64,
}

/// One root passed by the caller, with the label stored in the set.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SaveRootSource<'a>
{
    pub(crate) label: &'a str,
    pub(crate) path: &'a Path,
}

// scope: allow: the counter only makes generated names unique within this process and carries no other state
static NEXT_REVISION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub(crate) fn save_sets_root(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("save-sets");
}

pub(crate) fn save_set_directory(game_root: &Path, name: &str) -> PathBuf
{
    return save_sets_root(game_root).join(safe_name(name));
}

/// Shared content-addressed object store for every save set.
pub(crate) fn save_objects_root(game_root: &Path) -> PathBuf
{
    return save_sets_root(game_root).join("objects");
}

#[cfg(test)]
fn save_object_path(game_root: &Path, sha256: &str) -> PathBuf
{
    return save_content_store(game_root).object_path(sha256);
}

fn ensure_objects_from_manifest(
    game_root: &Path,
    manifest: &SaveRootManifest,
    source_root: &Path,
) -> Result<(), AppError>
{
    for file in &manifest.files
    {
        if !is_manifest_path_safe(&file.path)
        {
            return Err(AppError::Usage(format!(
                "unsafe save path in manifest: {}",
                file.path
            )));
        }
        ensure_save_object(game_root, &source_root.join(&file.path), &file.sha256)?;
    }
    return Ok(());
}

/// Store a file once by its SHA-256 (shared content-addressed store).
fn ensure_save_object(
    game_root: &Path,
    source: &Path,
    sha256: &str,
) -> Result<(), AppError>
{
    let object = save_content_store(game_root).ensure(source, sha256)?;
    // Object GC spares an unreferenced object while it is fresh, because a
    // capture stores objects before its revision reaches the index. A reused
    // object kept its old time; mark it used now so GC running alongside the
    // capture cannot collect it.
    if let Err(err) = fs::File::options()
        .write(true)
        .open(&object)
        .and_then(|file| file.set_modified(std::time::SystemTime::now()))
    {
        log_warn!("could not mark save object {} as in use: {err}", object.display());
    }
    return Ok(());
}

pub(crate) fn revision_directory(game_root: &Path, set: &str, revision: &str) -> PathBuf
{
    return save_set_directory(game_root, set)
        .join("revisions")
        .join(safe_name(revision));
}

pub(crate) fn read_save_set_index(
    game_root: &Path,
    name: &str,
) -> Result<SaveSetIndex, AppError>
{
    let path = index_path(game_root, name);
    let text = read_capped(&path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read save-set index {}", path.display()))?;
    return serde_json::from_str(&text).map_err(|err| {
        AppError::Usage(format!("invalid save-set index {}: {err}", path.display()))
    });
}

pub(crate) fn write_save_set_index(
    game_root: &Path,
    index: &SaveSetIndex,
) -> Result<(), AppError>
{
    let path = index_path(game_root, &index.name);
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(index)
        .map_err(|err| AppError::Tool(format!("serialize save-set index: {err}")))?;
    return write_text_atomic(&path, &format!("{text}\n"));
}

fn write_meta(game_root: &Path, meta: &SaveSetMeta) -> Result<(), AppError>
{
    let path = meta_path(game_root, &meta.name);
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(meta)
        .map_err(|err| AppError::Tool(format!("serialize save-set metadata: {err}")))?;
    return write_text_atomic(&path, &format!("{text}\n"));
}

pub(crate) fn is_save_set_present(game_root: &Path, name: &str) -> bool
{
    return index_path(game_root, name).is_file();
}

pub(crate) fn list_save_sets(
    game_root: &Path,
) -> Result<Vec<SaveSetSummary>, AppError>
{
    let root = save_sets_root(game_root);
    let Ok(entries) = fs::read_dir(&root) else {
        return Ok(Vec::new());
    };
    let mut sets = Vec::new();
    for entry in entries.flatten()
    {
        let path = entry.path();
        if !path.is_dir()
        {
            continue;
        }
        let index_path = path.join("index.json");
        let Ok(text) = read_capped(&index_path, MAX_CONTROL_FILE_BYTES) else {
            continue;
        };
        let Ok(index) = serde_json::from_str::<SaveSetIndex>(&text) else {
            continue;
        };
        let meta = read_meta(game_root, &index.name).ok();
        sets.push(SaveSetSummary {
            name: index.name.clone(),
            description: meta.and_then(|meta| meta.description),
            revisions: index.revisions.len(),
            active: index.active.clone(),
            updated_unix: index
                .revisions
                .last()
                .map(|revision| revision.captured_unix)
                .unwrap_or(0),
        });
    }
    sets.sort_by(|left, right| left.name.cmp(&right.name));
    return Ok(sets);
}

fn read_meta(game_root: &Path, name: &str) -> Result<SaveSetMeta, AppError>
{
    let path = meta_path(game_root, name);
    let text = read_capped(&path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read save-set metadata {}", path.display()))?;
    return serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid save-set metadata: {err}")));
}

pub(crate) fn find_revision<'a>(
    index: &'a SaveSetIndex,
    revision: Option<&str>,
) -> Option<&'a SaveSetRevision>
{
    let id = match revision
    {
        Some(id) => id,
        None => index.active.as_deref()?,
    };
    return index.revisions.iter().find(|entry| entry.id == id);
}

fn revision_id() -> String
{
    return format!("rev-{}-{}", unix_now(), unique_suffix());
}

fn unique_suffix() -> String
{
    // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
    let sequence = NEXT_REVISION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.subsec_nanos())
        .unwrap_or(0);
    return format!("{}-{}-{}", std::process::id(), nanos, sequence);
}

/// Folders a save root can hold that are the player's media, not game state:
/// GTA San Andreas keeps the radio's own tracks and the camera's photos in
/// its user-files folder beside the saves and settings.
const PLAYER_MEDIA_FOLDERS: [&str; 2] = ["User Tracks", "Gallery"];

/// Whether a root-relative path lies in a player media folder. A set does not
/// own those files: they stay in place through a session and are neither
/// captured, compared nor replaced, so a new song or photo is not a save
/// change and the music library is not copied into the vault.
pub(crate) fn is_player_media_path(path: &str) -> bool
{
    let Some((folder, _)) = path.split_once('/') else {
        return false;
    };
    return PLAYER_MEDIA_FOLDERS.iter().any(|media| media.eq_ignore_ascii_case(folder));
}

/// Build a manifest of every file under `root` but the player's media.
/// Missing roots yield an empty manifest so a set can still be created before
/// the game has written saves.
pub(crate) fn manifest_for_root(
    root: &Path,
    label: &str,
) -> Result<SaveRootManifest, AppError>
{
    let mut files = Vec::new();
    let mut total_bytes = 0u64;
    if root.is_dir()
    {
        for file in collect_files_recursive(root)?
        {
            let Ok(relative) = file.strip_prefix(root) else {
                continue;
            };
            let path = normalize_path(&relative.to_string_lossy());
            if path.is_empty() || is_player_media_path(&path)
            {
                continue;
            }
            let bytes = fs::metadata(&file)
                .with_context(|| format!("read metadata {}", file.display()))?
                .len();
            let sha256 = sha256_file(&file)?;
            total_bytes += bytes;
            files.push(SaveFileManifest {
                path,
                sha256,
                bytes,
            });
        }
    }
    files.sort_by(|left, right| left.path.cmp(&right.path));
    return Ok(SaveRootManifest {
        label: label.to_string(),
        files,
        total_bytes,
    });
}

pub(crate) fn manifest_for_roots(
    roots: &[SaveRootSource<'_>],
) -> Result<Vec<SaveRootManifest>, AppError>
{
    let mut manifests = Vec::new();
    for root in roots
    {
        let manifest_for_root_value = manifest_for_root(root.path, root.label);
        manifests.push(manifest_for_root_value?);
    }
    return Ok(manifests);
}

/// Copy the files a manifest names from `root` into `target`. Used for capture
/// and session snapshots; never writes to `root`.
pub(crate) fn copy_manifest_files(
    root: &Path,
    manifest: &SaveRootManifest,
    target: &Path,
) -> Result<(), AppError>
{
    for file in &manifest.files
    {
        if !is_manifest_path_safe(&file.path)
        {
            return Err(AppError::Usage(format!(
                "unsafe save path in manifest: {}",
                file.path
            )));
        }
        let source = root.join(&file.path);
        let destination = target.join(&file.path);
        if let Some(parent) = destination.parent()
        {
            fs::create_dir_all(parent)?;
        }
        copy_file_atomic(&source, &destination)?;
    }
    return Ok(());
}

fn save_content_store(game_root: &Path) -> super::content_store::ContentStore
{
    return super::content_store::ContentStore::new(save_objects_root(game_root));
}

fn index_path(game_root: &Path, name: &str) -> PathBuf
{
    return save_set_directory(game_root, name).join("index.json");
}

fn meta_path(game_root: &Path, name: &str) -> PathBuf
{
    return save_set_directory(game_root, name).join("set.json");
}

fn is_manifest_path_safe(path: &str) -> bool
{
    return crate::reporting::is_contained_relative_path(path);
}
