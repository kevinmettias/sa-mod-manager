use crate::prelude::*;
use super::save_inspect::{SaveMetadata, inspect_save_metadata};
use super::snapshot_age::{tree_bytes, tree_is_stale};
use std::time::{Duration, SystemTime};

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

fn save_content_store(game_root: &Path) -> super::content_store::ContentStore
{
    return super::content_store::ContentStore::new(save_objects_root(game_root));
}

#[cfg(test)]
fn save_object_path(game_root: &Path, sha256: &str) -> PathBuf
{
    return save_content_store(game_root).object_path(sha256);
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

fn ensure_objects_from_manifest(
    game_root: &Path,
    manifest: &SaveRootManifest,
    source_root: &Path,
) -> Result<(), AppError>
{
    for file in &manifest.files
    {
        if !manifest_path_is_safe(&file.path)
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

pub(crate) fn revision_directory(game_root: &Path, set: &str, revision: &str) -> PathBuf
{
    return save_set_directory(game_root, set)
        .join("revisions")
        .join(safe_name(revision));
}

fn index_path(game_root: &Path, name: &str) -> PathBuf
{
    return save_set_directory(game_root, name).join("index.json");
}

fn meta_path(game_root: &Path, name: &str) -> PathBuf
{
    return save_set_directory(game_root, name).join("set.json");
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

fn read_meta(game_root: &Path, name: &str) -> Result<SaveSetMeta, AppError>
{
    let path = meta_path(game_root, name);
    let text = read_capped(&path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read save-set metadata {}", path.display()))?;
    return serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid save-set metadata: {err}")));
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

pub(crate) fn save_set_exists(game_root: &Path, name: &str) -> bool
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

fn unique_suffix() -> String
{
    let sequence = NEXT_REVISION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.subsec_nanos())
        .unwrap_or(0);
    return format!("{}-{}-{}", std::process::id(), nanos, sequence);
}

fn revision_id() -> String
{
    return format!("rev-{}-{}", unix_now(), unique_suffix());
}

/// Build a manifest of every file under `root`. Missing roots yield an empty
/// manifest so a set can still be created before the game has written saves.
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
            if path.is_empty()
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

fn manifest_path_is_safe(path: &str) -> bool
{
    if path.trim().is_empty()
    {
        return false;
    }
    let candidate = Path::new(path);
    if candidate.is_absolute()
    {
        return false;
    }
    return !candidate
        .components()
        .any(|component| matches!(component, std::path::Component::ParentDir));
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
        if !manifest_path_is_safe(&file.path)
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

/// Make `root` match the manifest: remove files the manifest does not name,
/// then copy every named file from `source_for` and verify its hash. Only files
/// are touched; unrelated directories are left in place and empty ones are not
/// removed.
pub(crate) fn replace_root_from_sources(
    root: &Path,
    manifest: &SaveRootManifest,
    source_for: impl Fn(&SaveFileManifest) -> PathBuf,
) -> Result<usize, AppError>
{
    // Verify every source against the manifest before touching the root. A
    // corrupt or missing object must fail the restore while the destination is
    // still the previous state, not after some files were already replaced.
    for file in &manifest.files
    {
        if !manifest_path_is_safe(&file.path)
        {
            return Err(AppError::Usage(format!(
                "unsafe save path in manifest: {}",
                file.path
            )));
        }
        let source = source_for(file);
        if !source.is_file()
        {
            return Err(AppError::Tool(format!(
                "restore source for {} is missing: {}",
                file.path,
                source.display()
            )));
        }
        let actual = sha256_file(&source)?;
        if actual != file.sha256
        {
            return Err(AppError::Tool(format!(
                "restore source for {} does not match its manifest hash (expected {}, found {})",
                file.path, file.sha256, actual
            )));
        }
    }
    let keep: BTreeSet<&str> = manifest.files.iter().map(|file| file.path.as_str()).collect();
    if root.is_dir()
    {
        for file in collect_files_recursive(root)?
        {
            let Ok(relative) = file.strip_prefix(root) else {
                continue;
            };
            let path = normalize_path(&relative.to_string_lossy());
            if keep.contains(path.as_str())
            {
                continue;
            }
            fs::remove_file(&file)
                .with_context(|| format!("remove {}", file.display()))?;
        }
    }
    else
    {
        fs::create_dir_all(root)?;
    }
    let mut restored = 0usize;
    for file in &manifest.files
    {
        let source = source_for(file);
        let destination = root.join(&file.path);
        if let Some(parent) = destination.parent()
        {
            fs::create_dir_all(parent)?;
        }
        copy_file_atomic(&source, &destination)?;
        let actual = sha256_file(&destination)?;
        if actual != file.sha256
        {
            return Err(AppError::Tool(format!(
                "restored save {} does not match its manifest hash",
                destination.display()
            )));
        }
        restored += 1;
    }
    return Ok(restored);
}

/// Restore a root from a snapshot directory (session pre-images).
pub(crate) fn replace_root_from_manifest(
    root: &Path,
    snapshot_dir: &Path,
    manifest: &SaveRootManifest,
) -> Result<usize, AppError>
{
    return replace_root_from_sources(root, manifest, |file| {
        snapshot_dir.join(&file.path)
    });
}

/// Human-readable differences between the expected and current manifests.
pub(crate) fn manifest_differences(
    expected: &[SaveRootManifest],
    actual: &[SaveRootManifest],
) -> Vec<String>
{
    let mut differences = Vec::new();
    for (index, expected_root) in expected.iter().enumerate()
    {
        let Some(actual_root) = actual.get(index) else {
            differences.push(format!(
                "root {} ({}) is missing",
                index, expected_root.label
            ));
            continue;
        };
        let expected_files: BTreeMap<&str, &str> = expected_root
            .files
            .iter()
            .map(|file| (file.path.as_str(), file.sha256.as_str()))
            .collect();
        let actual_files: BTreeMap<&str, &str> = actual_root
            .files
            .iter()
            .map(|file| (file.path.as_str(), file.sha256.as_str()))
            .collect();
        for path in expected_files.keys()
        {
            match actual_files.get(path)
            {
                None => differences.push(format!(
                    "{}: removed outside the manager",
                    path
                )),
                Some(sha256) if *sha256 != expected_files[path] => differences.push(format!(
                    "{}: changed outside the manager",
                    path
                )),
                _ => {}
            }
        }
        for path in actual_files.keys()
        {
            if !expected_files.contains_key(path)
            {
                differences.push(format!(
                    "{}: added outside the manager",
                    path
                ));
            }
        }
    }
    for (index, actual_root) in actual.iter().enumerate().skip(expected.len())
    {
        differences.push(format!(
            "root {} ({}) was not part of the set",
            index, actual_root.label
        ));
    }
    return differences;
}

pub(crate) fn revision_exists(game_root: &Path, set: &str, revision: &str) -> bool
{
    return revision_directory(game_root, set, revision)
        .join("revision.json")
        .is_file();
}

/// What a revision store reads: the revision, the manifests to record, the live
/// roots to copy, and whether the files are folded from an existing directory.
struct RevisionStore<'a>
{
    game_root: &'a Path,
    revision: &'a SaveSetRevision,
    manifests: &'a [SaveRootManifest],
    sources: Option<&'a [SaveRootSource<'a>]>,
    copy_from: Option<&'a Path>,
}

/// Store manifests and copied files as a revision directory.
fn store_revision(set: &str, store: &RevisionStore<'_>) -> Result<(), AppError>
{
    let RevisionStore { game_root, revision, .. } = *store;
    let directory = revision_directory(game_root, set, &revision.id);
    if directory.exists()
    {
        // A revision exists once the index records it. A directory the index
        // does not name is what a failed or interrupted store left behind;
        // keeping it would block every retry with this id (a session's capture
        // id is fixed), so it is cleared and the revision written in full.
        let indexed = read_save_set_index(game_root, set)
            .map(|index| index.revisions.iter().any(|existing| existing.id == revision.id))
            .unwrap_or(false);
        if indexed
        {
            return Err(AppError::Tool(format!(
                "save revision directory already exists: {}",
                directory.display()
            )));
        }
        log_warn!(
            "clearing an incomplete save revision left by an interrupted capture: {}",
            directory.display()
        );
        fs::remove_dir_all(&directory)
            .with_context(|| format!("clear incomplete revision {}", directory.display()))?;
    }
    fs::create_dir_all(&directory)?;
    let stored = store_revision_contents(&directory, store);
    if stored.is_err()
    {
        // Leave no partial revision behind for a retry to trip over.
        let _ = fs::remove_dir_all(&directory);
    }
    return stored;
}

fn store_revision_contents(
    directory: &Path,
    store: &RevisionStore<'_>,
) -> Result<(), AppError>
{
    let RevisionStore {
        game_root,
        revision,
        manifests,
        sources,
        copy_from,
    } = *store;
    if let Some(copy_from) = copy_from
    {
        // Branches share the object store. Legacy revisions keep their files
        // under roots/; fold them into objects while branching.
        for (index, manifest) in manifests.iter().enumerate()
        {
            ensure_objects_from_manifest(
                game_root,
                manifest,
                &copy_from.join("roots").join(index.to_string()),
            )?;
        }
    }
    else if let Some(sources) = sources
    {
        for (index, manifest) in manifests.iter().enumerate()
        {
            let Some(source) = sources.get(index) else {
                continue;
            };
            ensure_objects_from_manifest(game_root, manifest, source.path)?;
        }
    }
    let text = serde_json::to_string_pretty(revision)
        .map_err(|err| AppError::Tool(format!("serialize save-set revision: {err}")))?;
    write_text_atomic(&directory.join("revision.json"), &format!("{text}\n"))?;
    return Ok(());
}

/// Read semantic metadata from a checksum-valid GTA SA save in the captured
/// roots. Other games/formats yield `None`, so no guessed values enter history.
fn save_metadata_from_roots(roots: &[SaveRootSource<'_>]) -> Option<SaveMetadata>
{
    for root in roots
    {
        let Ok(files) = collect_files_recursive(root.path)
        else
        {
            continue;
        };
        for file in files
        {
            let name = file
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_default();
            if !name.starts_with("GTASAsf") || !name.ends_with(".b")
            {
                continue;
            }
            if let Some(metadata) = inspect_save_metadata(&file)
            {
                return Some(metadata);
            }
        }
    }
    return None;
}

fn revision_from_roots(
    roots: &[SaveRootManifest],
    reason: &str,
    source: &str,
    parent: Option<String>,
) -> SaveSetRevision
{
    let file_count = roots.iter().map(|root| root.files.len()).sum();
    let total_bytes = roots.iter().map(|root| root.total_bytes).sum();
    return SaveSetRevision {
        id: revision_id(),
        captured_unix: unix_now(),
        reason: reason.to_string(),
        source: source.to_string(),
        parent,
        label: None,
        tags: Vec::new(),
        capture_provider: Some("save-file".to_string()),
        capture_format: None,
        linked_artifacts: Vec::new(),
        save_metadata: None,
        roots: roots.to_vec(),
        file_count,
        total_bytes,
    };
}

pub(crate) enum NewSaveSetSource<'a>
{
    Live(&'a [SaveRootSource<'a>]),
    Empty(&'a [SaveRootSource<'a>]),
    FromSet { set: &'a str, revision: Option<&'a str> },
}

/// Create the first revision of a set from the live save folders.
fn create_live_revision(
    game_root: &Path,
    name: &str,
    roots: &[SaveRootSource<'_>],
    index: &mut SaveSetIndex,
) -> Result<(), AppError>
{
        let manifests = manifest_for_roots(roots)?;
    let mut revision = revision_from_roots(
        &manifests,
        "created from live saves",
        "live",
        None,
    );
    revision.save_metadata = save_metadata_from_roots(roots);
    store_revision(
        &name,
        &RevisionStore {
            game_root,
            revision: &revision,
            manifests: &manifests,
            sources: Some(roots),
            copy_from: None,
        },
    )?;
    index.active = Some(revision.id.clone());
    index.revisions.push(revision);
    index.last_live = Some(manifests);

    return Ok(());
}

/// Create the first revision of a set with empty roots.
fn create_empty_revision(
    game_root: &Path,
    name: &str,
    roots: &[SaveRootSource<'_>],
    index: &mut SaveSetIndex,
) -> Result<(), AppError>
{
        let manifests = roots
        .iter()
        .map(|root| SaveRootManifest {
            label: root.label.to_string(),
            files: Vec::new(),
            total_bytes: 0,
        })
        .collect::<Vec<_>>();
    let revision = revision_from_roots(
        &manifests,
        "created empty",
        "empty",
        None,
    );
    store_revision(
        &name,
        &RevisionStore {
            game_root,
            revision: &revision,
            manifests: &manifests,
            sources: Some(roots),
            copy_from: None,
        },
    )?;
    index.active = Some(revision.id.clone());
    index.revisions.push(revision);
    // The live folder holds someone else's (shared) saves, never this
    // set's; there is no last-live state to compare yet, as for a
    // branched set. Recording the empty manifest made every shared save
    // read as a change made outside the manager.
    index.last_live = None;

    return Ok(());
}

/// Branch a new set's first revision from another set's revision.
fn create_branched_revision(
    game_root: &Path,
    name: &str,
    source: (&str, Option<&str>),
    index: &mut SaveSetIndex,
) -> Result<(), AppError>
{
    let (set, revision) = source;
        let source_index = read_save_set_index(game_root, set)?;
    let Some(source_revision) = find_revision(&source_index, revision) else {
        return Err(AppError::Usage(format!(
            "save set `{set}` has no revision `{}`",
            revision.unwrap_or("(active)")
        )));
    };
    let source_directory = revision_directory(game_root, set, &source_revision.id);
    let mut branched = source_revision.clone();
    branched.id = revision_id();
    branched.captured_unix = unix_now();
    branched.reason = format!("branched from {set}/{}", source_revision.id);
    branched.source = "branch".to_string();
    branched.parent = Some(source_revision.id.clone());
    branched.label = None;
    branched.tags.clear();
    store_revision(
        &name,
        &RevisionStore {
            game_root,
            revision: &branched,
            manifests: &branched.roots,
            sources: None,
            copy_from: Some(&source_directory),
        },
    )?;
    index.active = Some(branched.id.clone());
    index.revisions.push(branched);
    return Ok(());
}

pub(crate) fn create_save_set(
    game_root: &Path,
    name: &str,
    description: Option<&str>,
    source: NewSaveSetSource<'_>,
) -> Result<SaveSetSummary, AppError>
{
    let name = safe_name(name);
    if name.is_empty()
    {
        return Err(AppError::Usage("save-set name is empty".to_string()));
    }
    if name.eq_ignore_ascii_case("objects")
    {
        return Err(AppError::Usage(
            "`objects` is reserved for the shared save object store".to_string(),
        ));
    }
    if save_set_exists(game_root, &name)
    {
        return Err(AppError::Usage(format!(
            "save set `{name}` already exists"
        )));
    }
    ensure_state(game_root)?;
    let mut index = SaveSetIndex {
        version: 1,
        name: name.clone(),
        revisions: Vec::new(),
        active: None,
        last_live: None,
    };
    let origin;
    match source
    {
        NewSaveSetSource::Live(roots) =>
        {
            origin = "live";
            create_live_revision(game_root, &name, roots, &mut index)?;
        }
        NewSaveSetSource::Empty(roots) =>
        {
            origin = "empty";
            create_empty_revision(game_root, &name, roots, &mut index)?;
        }
        NewSaveSetSource::FromSet { set, revision } =>
        {
            origin = "branch";
            create_branched_revision(game_root, &name, (set, revision), &mut index)?;
        }
    }
    index.version = 1;
    write_save_set_index(game_root, &index)?;
    let now = unix_now();
    write_meta(
        game_root,
        &SaveSetMeta {
            version: 1,
            name: name.clone(),
            created_unix: now,
            updated_unix: now,
            description: description.map(str::to_string),
            origin: origin.to_string(),
        },
    )?;
    return read_summary(game_root, &name);
}

fn read_summary(game_root: &Path, name: &str) -> Result<SaveSetSummary, AppError>
{
    let index = read_save_set_index(game_root, name)?;
    let meta = read_meta(game_root, name)?;
    return Ok(SaveSetSummary {
        name: index.name,
        description: meta.description,
        revisions: index.revisions.len(),
        active: index.active,
        updated_unix: meta.updated_unix,
    });
}

/// How a capture identifies itself. `revision_id` makes a journaled capture
/// idempotent: a session records the id before capturing, so a crash between
/// the revision write and the session update adopts the existing revision
/// instead of creating a duplicate. `parent_override` records the revision a
/// managed session actually launched: the set's active revision may have moved
/// on while the game ran.
#[derive(Default)]
pub(crate) struct CaptureOptions<'a>
{
    pub(crate) parent_override: Option<&'a str>,
    pub(crate) revision_id: Option<&'a str>,
}

/// One capture: the set to write, the live roots to read, why, and how the new
/// revision identifies itself.
pub(crate) struct CaptureRequest<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) name: &'a str,
    pub(crate) roots: &'a [SaveRootSource<'a>],
    /// Free-text reason recorded on the revision.
    pub(crate) reason: &'a str,
    /// Provider that produced the save state (`live`, `session`, ...).
    pub(crate) source: &'a str,
    /// Make the captured revision the set's active one.
    pub(crate) make_active: bool,
    pub(crate) options: CaptureOptions<'a>,
}

pub(crate) fn capture_save_set(request: CaptureRequest<'_>) -> Result<SaveSetRevision, AppError>
{
    return capture_save_set_with_options(request);
}

pub(crate) fn capture_save_set_with_options(
    request: CaptureRequest<'_>,
) -> Result<SaveSetRevision, AppError>
{
    let CaptureRequest {
        game_root,
        name,
        roots,
        reason,
        source,
        make_active,
        options,
    } = request;
    let mut index = read_save_set_index(game_root, name)?;
    let manifests = manifest_for_roots(roots)?;
    let parent = options
        .parent_override
        .map(str::to_string)
        .or_else(|| index.active.clone());
    if let Some(id) = options.revision_id
        && let Some(existing) = index.revisions.iter().find(|revision| revision.id == id)
    {
        // The previous run already wrote this revision. Adopt it only when the
        // live saves still match: the game may have saved more after the
        // manager died, and that progress must become a new revision.
        if existing.roots == manifests
        {
            return Ok(existing.clone());
        }
    }
    let mut revision = revision_from_roots(&manifests, reason, source, parent);
    revision.save_metadata = save_metadata_from_roots(roots);
    if let Some(id) = options.revision_id
    {
        let id = safe_name(id);
        if !id.is_empty() && !index.revisions.iter().any(|revision| revision.id == id)
        {
            revision.id = id;
        }
    }
    store_revision(
        name,
        &RevisionStore {
            game_root,
            revision: &revision,
            manifests: &manifests,
            sources: Some(roots),
            copy_from: None,
        },
    )?;
    if make_active
    {
        index.active = Some(revision.id.clone());
    }
    index.revisions.push(revision.clone());
    write_save_set_index(game_root, &index)?;
    let mut meta = read_meta(game_root, name)?;
    meta.updated_unix = unix_now();
    write_meta(game_root, &meta)?;
    return Ok(revision);
}

/// Import a directory (for example a snapshot produced by a runtime hook, an
/// emulator save state or a manual export) as a revision of a set. The source
/// label is recorded so later tooling can tell provenance apart.
pub(crate) struct ImportSaveRevision<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) save_set: &'a str,
    pub(crate) source_root: &'a Path,
    pub(crate) reason: &'a str,
    pub(crate) source_label: &'a str,
    pub(crate) label: Option<&'a str>,
    pub(crate) tags: &'a [String],
    /// What produced the snapshot: `save-file` by default, or a runtime,
    /// emulator, input-lab or xvpe provider.
    pub(crate) provider: Option<&'a str>,
    /// Provider-specific format name, when the snapshot is not a plain save.
    pub(crate) format: Option<&'a str>,
    pub(crate) make_active: bool,
}

pub(crate) fn import_save_revision(
    request: ImportSaveRevision<'_>,
) -> Result<SaveSetRevision, AppError>
{
    let provider = request
        .provider
        .map(str::trim)
        .filter(|provider| !provider.is_empty())
        .unwrap_or("save-file");
    let Some(descriptor) = super::capture_bridge::capture_provider_descriptor(provider)
    else
    {
        return Err(AppError::Usage(format!(
            "unknown capture provider `{provider}`; expected save-file, runtime, emulator, \
             input-lab or xvpe"
        )));
    };
    let mut import_format = request
        .format
        .map(str::trim)
        .filter(|format| !format.is_empty())
        .map(str::to_string);
    let mut staged: Option<PathBuf> = None;
    let source_root: &Path = if request.source_root.is_dir()
    {
        request.source_root
    }
    else if request.source_root.is_file()
    {
        // A single file can represent machine state (an emulator save state),
        // but never a save-file root or a recorded input: those are directories
        // or linked artifacts, not revisions.
        if !(descriptor.machine_state && !descriptor.file_state)
        {
            return Err(AppError::Usage(format!(
                "provider `{}` cannot import a single file as a revision; use a directory or link the artifact to a save revision",
                descriptor.kind
            )));
        }
        let inspection = inspect_artifact(
            descriptor.kind,
            import_format.as_deref(),
            request.source_root,
        )?;
        if !inspection.valid
        {
            return Err(AppError::Usage(format!(
                "{} file {} failed {} validation: {}",
                descriptor.kind,
                request.source_root.display(),
                inspection.format.as_deref().unwrap_or("its declared"),
                inspection.notes.join("; ")
            )));
        }
        if import_format.is_none()
        {
            import_format = inspection.format;
        }
        let file_name = request.source_root.file_name().ok_or_else(|| {
            AppError::Usage(format!(
                "import source has no file name: {}",
                request.source_root.display()
            ))
        })?;
        static NEXT_STAGING: std::sync::atomic::AtomicU64 =
            std::sync::atomic::AtomicU64::new(0);
        let sequence =
            NEXT_STAGING.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let staging = state_directory(request.game_root)
            .join("import-staging")
            .join(format!(
                "import-{}-{}-{sequence}",
                std::process::id(),
                unix_now()
            ));
        fs::create_dir_all(&staging)?;
        let staged_file = staging.join(file_name);
        if let Err(err) = copy_file_atomic(request.source_root, &staged_file)
        {
            let _ = fs::remove_dir_all(&staging);
            return Err(err);
        }
        staged = Some(staging);
        match staged.as_deref()
        {
            Some(path) => path,
            None =>
            {
                return Err(AppError::Usage(
                    "the save import staging directory was not created".to_string(),
                ));
            }
        }
    }
    else
    {
        return Err(AppError::Usage(format!(
            "save import source does not exist: {}",
            request.source_root.display()
        )));
    };
    let result = import_save_revision_from(
        &request,
        source_root,
        descriptor,
        import_format,
    );
    if let Some(staging) = staged
    {
        // The revision's files live in the content-addressed object store; the
        // staging copy is only the source for that store.
        let _ = fs::remove_dir_all(staging);
    }
    return result;
}

fn import_save_revision_from(
    request: &ImportSaveRevision<'_>,
    source_root: &Path,
    descriptor: &super::capture_bridge::CaptureProviderDescriptor,
    import_format: Option<String>,
) -> Result<SaveSetRevision, AppError>
{
    let roots = [SaveRootSource {
        label: "imported",
        path: source_root,
    }];
    let mut index = read_save_set_index(request.game_root, request.save_set)?;
    let manifests = manifest_for_roots(&roots)?;
    let parent = index.active.clone();
    let mut revision = revision_from_roots(
        &manifests,
        request.reason,
        request.source_label,
        parent,
    );
    revision.save_metadata = save_metadata_from_roots(&roots);
    if let Some(label) = request
        .label
        .map(str::trim)
        .filter(|label| !label.is_empty())
    {
        revision.label = Some(label.to_string());
    }
    for tag in request
        .tags
        .iter()
        .map(|tag| tag.trim())
        .filter(|tag| !tag.is_empty())
    {
        if !revision.tags.iter().any(|existing| existing == tag)
        {
            revision.tags.push(tag.to_string());
        }
    }
    revision.capture_provider = Some(descriptor.kind.to_string());
    revision.capture_format = import_format;
    store_revision(
        request.save_set,
        &RevisionStore {
            game_root: request.game_root,
            revision: &revision,
            manifests: &manifests,
            sources: Some(&roots),
            copy_from: None,
        },
    )?;
    if request.make_active
    {
        index.active = Some(revision.id.clone());
    }
    index.revisions.push(revision.clone());
    write_save_set_index(request.game_root, &index)?;
    let mut meta = read_meta(request.game_root, request.save_set)?;
    meta.updated_unix = unix_now();
    write_meta(request.game_root, &meta)?;
    return Ok(revision);
}

/// One save set and revision to operate on.
pub(crate) struct SaveRevisionTarget<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) set: &'a str,
    pub(crate) revision_id: &'a str,
}

/// An external artifact to link: its provider, optional format, and path.
pub(crate) struct SaveArtifactLink<'a>
{
    pub(crate) provider: &'a str,
    pub(crate) format: Option<&'a str>,
    pub(crate) path: &'a Path,
}

/// An artifact already linked to a revision, named by its provider and path.
pub(crate) struct SaveArtifactKey<'a>
{
    pub(crate) provider: &'a str,
    pub(crate) path: &'a Path,
}

/// Link an external artifact (for example an Input Lab recording) to a save
/// revision. The artifact is hashed and its path recorded; the manager never
/// copies or moves it.
pub(crate) fn link_save_artifact(
    target: &SaveRevisionTarget<'_>,
    link: &SaveArtifactLink<'_>,
) -> Result<LinkedArtifact, AppError>
{
    let SaveRevisionTarget {
        game_root,
        set,
        revision_id,
    } = *target;
    let SaveArtifactLink {
        provider,
        format,
        path,
    } = *link;
    let provider = provider.trim().to_ascii_lowercase();
    let Some(descriptor) = super::capture_bridge::capture_provider_descriptor(&provider)
    else
    {
        return Err(AppError::Usage(format!(
            "unknown artifact provider `{provider}`; expected save-file, runtime, emulator, \
             input-lab or xvpe"
        )));
    };
    if !path.exists()
    {
        return Err(AppError::Usage(format!(
            "artifact path does not exist: {}",
            path.display()
        )));
    }
    let inspection = inspect_artifact(descriptor.kind, format, path)?;
    if !inspection.valid
    {
        return Err(AppError::Usage(format!(
            "{} artifact {} does not pass {} format validation: {}",
            descriptor.kind,
            path.display(),
            inspection.format.as_deref().unwrap_or("its declared"),
            inspection.notes.join("; ")
        )));
    }
    let sha256 = if path.is_dir()
    {
        hash_tree(path)?.tree_sha256
    }
    else
    {
        sha256_file(path)?
    };
    let artifact = LinkedArtifact {
        provider: descriptor.kind.to_string(),
        format: inspection.format,
        format_valid: Some(inspection.valid),
        format_notes: inspection.notes,
        emulator_context: inspection.emulator_context,
        path: fs::canonicalize(path)
            .unwrap_or_else(|_| path.to_path_buf())
            .display()
            .to_string(),
        sha256,
    };
    let mut index = read_save_set_index(game_root, set)?;
    let Some(revision) = index
        .revisions
        .iter_mut()
        .find(|revision| revision.id == revision_id)
    else
    {
        return Err(AppError::Usage(format!(
            "save set `{set}` has no revision `{revision_id}`"
        )));
    };
    let stored = if let Some(existing) = revision.linked_artifacts.iter_mut().find(
        |existing| {
            existing.provider == artifact.provider
                && existing.path == artifact.path
                && existing.format == artifact.format
        },
    )
    {
        if existing.sha256 == artifact.sha256
        {
            return Ok(existing.clone());
        }
        // The artifact was re-recorded in place; keep one link with the new
        // content hash rather than refusing or duplicating it.
        existing.sha256 = artifact.sha256.clone();
        existing.format_valid = artifact.format_valid;
        existing.format_notes = artifact.format_notes.clone();
        existing.emulator_context = artifact.emulator_context.clone();
        existing.clone()
    }
    else
    {
        revision.linked_artifacts.push(artifact.clone());
        artifact.clone()
    };
    let updated = revision.clone();
    write_save_set_index(game_root, &index)?;
    let revision_path =
        revision_directory(game_root, set, revision_id).join("revision.json");
    if revision_path.is_file()
    {
        let text = serde_json::to_string_pretty(&updated)
            .map_err(|err| AppError::Tool(format!("serialize revision: {err}")))?;
        write_text_atomic(&revision_path, &format!("{text}\n"))?;
    }
    return Ok(stored);
}

/// Detach a linked artifact from a revision. The artifact itself is untouched.
pub(crate) fn unlink_save_artifact(
    target: &SaveRevisionTarget<'_>,
    key: &SaveArtifactKey<'_>,
) -> Result<bool, AppError>
{
    let SaveRevisionTarget {
        game_root,
        set,
        revision_id,
    } = *target;
    let SaveArtifactKey { provider, path } = *key;
    let provider = provider.trim().to_ascii_lowercase();
    let canonical = fs::canonicalize(path)
        .unwrap_or_else(|_| path.to_path_buf())
        .display()
        .to_string();
    let mut index = read_save_set_index(game_root, set)?;
    let Some(revision) = index
        .revisions
        .iter_mut()
        .find(|revision| revision.id == revision_id)
    else
    {
        return Err(AppError::Usage(format!(
            "save set `{set}` has no revision `{revision_id}`"
        )));
    };
    let before = revision.linked_artifacts.len();
    revision.linked_artifacts.retain(|artifact| {
        !(artifact.provider == provider && artifact.path == canonical)
    });
    if revision.linked_artifacts.len() == before
    {
        return Err(AppError::Usage(format!(
            "revision `{revision_id}` has no `{provider}` artifact at {}",
            path.display()
        )));
    }
    let updated = revision.clone();
    write_save_set_index(game_root, &index)?;
    let revision_path =
        revision_directory(game_root, set, revision_id).join("revision.json");
    if revision_path.is_file()
    {
        let text = serde_json::to_string_pretty(&updated)
            .map_err(|err| AppError::Tool(format!("serialize revision: {err}")))?;
        write_text_atomic(&revision_path, &format!("{text}\n"))?;
    }
    return Ok(true);
}

/// A revision's manual label and tags; `clear` removes both.
pub(crate) struct RevisionLabel<'a>
{
    pub(crate) label: Option<&'a str>,
    pub(crate) tags: &'a [String],
    pub(crate) clear: bool,
}

pub(crate) fn label_save_revision(
    target: &SaveRevisionTarget<'_>,
    changes: &RevisionLabel<'_>,
) -> Result<SaveSetRevision, AppError>
{
    let SaveRevisionTarget {
        game_root,
        set,
        revision_id,
    } = *target;
    let RevisionLabel { label, tags, clear } = *changes;
    let mut index = read_save_set_index(game_root, set)?;
    let Some(revision) = index
        .revisions
        .iter_mut()
        .find(|revision| revision.id == revision_id)
    else
    {
        return Err(AppError::Usage(format!(
            "save set `{set}` has no revision `{revision_id}`"
        )));
    };
    if clear
    {
        revision.label = None;
        revision.tags.clear();
    }
    else
    {
        if let Some(label) = label.map(str::trim).filter(|label| !label.is_empty())
        {
            revision.label = Some(label.to_string());
        }
        for tag in tags.iter().map(|tag| tag.trim()).filter(|tag| !tag.is_empty())
        {
            if !revision.tags.iter().any(|existing| existing == tag)
            {
                revision.tags.push(tag.to_string());
            }
        }
    }
    let updated = revision.clone();
    write_save_set_index(game_root, &index)?;
    // Keep the per-revision copy in sync; the index remains the authority.
    let revision_path = revision_directory(game_root, set, revision_id).join("revision.json");
    if revision_path.is_file()
    {
        let text = serde_json::to_string_pretty(&updated)
            .map_err(|err| AppError::Tool(format!("serialize revision: {err}")))?;
        write_text_atomic(&revision_path, &format!("{text}\n"))?;
    }
    return Ok(updated);
}

/// Materialize one revision into the live roots. The caller owns the
/// pre-session snapshot and restoration.
pub(crate) fn materialize_revision(
    game_root: &Path,
    name: &str,
    revision_id: &str,
    roots: &[SaveRootSource<'_>],
) -> Result<usize, AppError>
{
    let index = read_save_set_index(game_root, name)?;
    let Some(revision) = index.revisions.iter().find(|entry| entry.id == revision_id) else {
        return Err(AppError::Usage(format!(
            "save set `{name}` has no revision `{revision_id}`"
        )));
    };
    // A revision only restores into a live save root when its provider says it
    // represents save files. Emulator/XVPE machine state and recorded inputs
    // are import-only history; writing them into a save folder would corrupt
    // the profile's saves instead of restoring them.
    let provider = revision
        .capture_provider
        .as_deref()
        .unwrap_or("save-file");
    let Some(descriptor) = super::capture_bridge::capture_provider_descriptor(provider)
    else
    {
        return Err(AppError::Usage(format!(
            "revision `{revision_id}` names unknown capture provider `{provider}`; refusing to \
             restore it into a save root"
        )));
    };
    if !descriptor.file_state
    {
        return Err(AppError::Usage(format!(
            "revision `{revision_id}` was captured by `{}` and does not represent save files; it \
             cannot be restored into a save root",
            descriptor.kind
        )));
    }
    if revision.roots.len() != roots.len()
    {
        return Err(AppError::Usage(format!(
            "revision `{revision_id}` has {} root(s) but {} were provided",
            revision.roots.len(),
            roots.len()
        )));
    }
    let directory = revision_directory(game_root, name, revision_id);
    // Pair by stable labels, not array position: two roots supplied in a
    // different order must not receive each other's contents. Unlabeled legacy
    // revisions fall back to position.
    let mut by_label: BTreeMap<&str, (usize, &SaveRootManifest)> = BTreeMap::new();
    let mut labels_complete = true;
    for (position, manifest) in revision.roots.iter().enumerate()
    {
        if manifest.label.trim().is_empty()
            || by_label
                .insert(manifest.label.as_str(), (position, manifest))
                .is_some()
        {
            labels_complete = false;
            break;
        }
    }
    let unlabeled = revision
        .roots
        .iter()
        .all(|manifest| manifest.label.trim().is_empty());
    let single_root = revision.roots.len() == 1;
    if !labels_complete && !unlabeled && !single_root
    {
        return Err(AppError::Usage(format!(
            "revision `{revision_id}` has missing or duplicate root labels; it cannot be \
             materialized safely"
        )));
    }
    let mut restored = 0usize;
    for (position, root) in roots.iter().enumerate()
    {
        // A single-root revision cannot be swapped, so its label (for example
        // `imported` from a runtime snapshot) does not have to match the
        // session's root label.
        let (index, manifest) = if single_root
        {
            (0, &revision.roots[0])
        }
        else if labels_complete
        {
            *by_label.get(root.label).ok_or_else(|| {
                AppError::Usage(format!(
                    "revision `{revision_id}` has no root labelled `{}`",
                    root.label
                ))
            })?
        }
        else
        {
            (position, &revision.roots[position])
        };
        let legacy = directory.join("roots").join(index.to_string());
        let store = save_content_store(game_root);
        restored += replace_root_from_sources(root.path, manifest, |file| {
            if store.contains(&file.sha256)
            {
                return store.object_path(&file.sha256);
            }
            // A revision written before the object store keeps its files under
            // roots/.
            return legacy.join(&file.path);
        })?;
    }
    return Ok(restored);
}

/// One changed save between two revisions.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveFileChange
{
    pub(crate) path: String,
    pub(crate) from_sha256: String,
    pub(crate) to_sha256: String,
    pub(crate) from_bytes: u64,
    pub(crate) to_bytes: u64,
}

/// Per-root changes between two revisions of one set.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveRootDiff
{
    pub(crate) label: String,
    pub(crate) added: Vec<SaveFileManifest>,
    pub(crate) removed: Vec<SaveFileManifest>,
    pub(crate) changed: Vec<SaveFileChange>,
    pub(crate) unchanged: usize,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct SaveDiffCounts
{
    pub(crate) added: usize,
    pub(crate) removed: usize,
    pub(crate) changed: usize,
    pub(crate) unchanged: usize,
}

/// What changed between two save revisions. Purely manifest-based: it does not
/// read save files or objects, and it works for imported runtime snapshots.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveSetDiff
{
    pub(crate) save_set: String,
    pub(crate) from: String,
    pub(crate) to: String,
    pub(crate) roots: Vec<SaveRootDiff>,
    /// Semantic save metadata from each side, when both are GTA SA saves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) from_save: Option<SaveMetadata>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) to_save: Option<SaveMetadata>,
    #[serde(flatten)]
    pub(crate) files: SaveDiffCounts,
}

/// Pair the roots of two revisions by label when both sides have complete,
/// unique labels; otherwise fall back to position. This mirrors materialize so
/// a reordered capture is compared against the matching root, not its index.
fn revision_root_pairs<'revision>(
    left: &'revision SaveSetRevision,
    right: &'revision SaveSetRevision,
) -> Result<Vec<(&'revision SaveRootManifest, &'revision SaveRootManifest)>, AppError>
{
    if left.roots.len() != right.roots.len()
    {
        return Err(AppError::Usage(format!(
            "revisions have different root counts ({} and {}); they cannot be compared",
            left.roots.len(),
            right.roots.len()
        )));
    }
    let labelled = |revision: &'revision SaveSetRevision| {
        let mut by_label = BTreeMap::new();
        for manifest in &revision.roots
        {
            if manifest.label.trim().is_empty()
                || by_label.insert(manifest.label.as_str(), manifest).is_some()
            {
                return None;
            }
        }
        return Some(by_label);
    };
    if let (Some(left_labels), Some(right_labels)) = (labelled(left), labelled(right))
        && left_labels.keys().eq(right_labels.keys())
    {
        return Ok(left_labels
            .keys()
            .map(|label| (left_labels[label], right_labels[label]))
            .collect());
    }
    return Ok(left.roots.iter().zip(right.roots.iter()).collect());
}

/// Compare two revisions of a set (for example two mission attempts). Added,
/// removed and changed files are sorted by path.
pub(crate) fn diff_save_revisions(
    game_root: &Path,
    name: &str,
    from_id: &str,
    to_id: &str,
) -> Result<SaveSetDiff, AppError>
{
    let index = read_save_set_index(game_root, name)?;
    let find = |id: &str| {
        index
            .revisions
            .iter()
            .find(|revision| revision.id == id)
            .ok_or_else(|| {
                AppError::Usage(format!("save set `{name}` has no revision `{id}`"))
            })
    };
    let from = find(from_id)?;
    let to = find(to_id)?;
    let mut roots = Vec::new();
    let mut added_files = 0usize;
    let mut removed_files = 0usize;
    let mut changed_files = 0usize;
    let mut unchanged_files = 0usize;
    for (left, right) in revision_root_pairs(from, to)?
    {
        let mut before: BTreeMap<&str, &SaveFileManifest> = left
            .files
            .iter()
            .map(|file| (file.path.as_str(), file))
            .collect();
        let mut added = Vec::new();
        let mut changed = Vec::new();
        let mut unchanged = 0usize;
        for (path, file) in right
            .files
            .iter()
            .map(|file| (file.path.as_str(), file))
        {
            match before.remove(path)
            {
                Some(previous) if previous.sha256 != file.sha256 => {
                    changed.push(SaveFileChange {
                        path: path.to_string(),
                        from_sha256: previous.sha256.clone(),
                        to_sha256: file.sha256.clone(),
                        from_bytes: previous.bytes,
                        to_bytes: file.bytes,
                    });
                }
                Some(_) => unchanged += 1,
                None => added.push(file.clone()),
            }
        }
        let removed: Vec<SaveFileManifest> =
            before.values().map(|file| (*file).clone()).collect();
        added_files += added.len();
        removed_files += removed.len();
        changed_files += changed.len();
        unchanged_files += unchanged;
        roots.push(SaveRootDiff {
            label: if right.label.trim().is_empty()
            {
                left.label.clone()
            }
            else
            {
                right.label.clone()
            },
            added,
            removed,
            changed,
            unchanged,
        });
    }
    return Ok(SaveSetDiff {
        save_set: name.to_string(),
        from: from.id.clone(),
        to: to.id.clone(),
        roots,
        from_save: from.save_metadata.clone(),
        to_save: to.save_metadata.clone(),
        files: SaveDiffCounts {
            added: added_files,
            removed: removed_files,
            changed: changed_files,
            unchanged: unchanged_files,
        },
    });
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveObjectGcReport
{
    pub(crate) objects: usize,
    pub(crate) bytes: u64,
    pub(crate) removed: usize,
    /// Revision directories with no entry in the set index (for example a
    /// capture interrupted before the index update).
    #[serde(default)]
    pub(crate) orphan_revisions: usize,
    pub(crate) dry_run: bool,
}


/// Remove objects no revision references, moving them to the manager trash.
pub(crate) fn prune_save_objects(
    game_root: &Path,
    dry_run: DryRun,
) -> Result<SaveObjectGcReport, AppError>
{
    let dry_run = dry_run.is_check();
    let mut used = BTreeSet::new();
    let mut orphan_revisions = Vec::new();
    if let Ok(entries) = fs::read_dir(save_sets_root(game_root))
    {
        for entry in entries.flatten()
        {
            let path = entry.path();
            if !path.is_dir()
                || path.file_name().and_then(OsStr::to_str) == Some("objects")
            {
                continue;
            }
            let index_path = path.join("index.json");
            let text = read_capped(&index_path, MAX_CONTROL_FILE_BYTES).map_err(|err| {
                AppError::Usage(format!(
                    "save set {} has an unreadable index; object GC refused: {err}",
                    path.display()
                ))
            })?;
            let index = serde_json::from_str::<SaveSetIndex>(&text).map_err(|err| {
                AppError::Usage(format!(
                    "save set {} has an invalid index; object GC refused: {err}",
                    path.display()
                ))
            })?;
            let indexed: BTreeSet<String> = index
                .revisions
                .iter()
                .map(|revision| revision.id.clone())
                .collect();
            collect_set_object_usage(
                SetObjectUsage {
                    set_path: &path,
                    index: &index,
                    indexed: &indexed,
                },
                &mut used,
                &mut orphan_revisions,
            );
        }
    }
    let objects_root = save_objects_root(game_root);
    let unused_objects = collect_unused_objects(&objects_root, &used);
    let objects = unused_objects.count;
    let mut bytes = unused_objects.bytes;
    let unused = unused_objects.paths;
    let orphan_bytes: u64 = orphan_revisions
        .iter()
        .map(|path| tree_bytes(path))
        .sum();
    bytes += orphan_bytes;
    let removed = if dry_run || unused.is_empty()
    {
        0
    }
    else
    {
        super::trash::move_paths_to_trash(game_root, "save-objects", &unused)?;
        unused.len()
    };
    let orphan_revisions_removed = if dry_run || orphan_revisions.is_empty()
    {
        0
    }
    else
    {
        let count = orphan_revisions.len();
        super::trash::move_paths_to_trash(game_root, "save-revisions", &orphan_revisions)?;
        count
    };
    return Ok(SaveObjectGcReport {
        objects,
        bytes,
        removed,
        orphan_revisions: orphan_revisions_removed,
        dry_run,
    });
}

/// Record the object hashes one save set uses and its stale orphan revisions.
/// A save-set object or revision directory is an orphan after one day.
const ORPHAN_AGE: Duration = Duration::from_secs(24 * 60 * 60);

/// One save set's index and the object/revision state being collected.
struct SetObjectUsage<'a>
{
    set_path: &'a Path,
    index: &'a SaveSetIndex,
    indexed: &'a BTreeSet<String>,
}

fn collect_set_object_usage(
    set: SetObjectUsage<'_>,
    used: &mut BTreeSet<String>,
    orphan_revisions: &mut Vec<PathBuf>,
)
{
    let SetObjectUsage {
        set_path,
        index,
        indexed,
    } = set;
    for revision in &index.revisions
    {
        for manifest in &revision.roots
        {
            for file in &manifest.files
            {
                // Object file names are `safe_name(sha256)`.
                used.insert(safe_name(&file.sha256));
            }
        }
    }
    // A revision directory without an index entry was written by an
    // interrupted capture. Keep fresh ones for a live writer.
    let Ok(revision_dirs) = fs::read_dir(set_path.join("revisions")) else {
        return;
    };
    for revision_dir in revision_dirs.flatten()
    {
        let revision_path = revision_dir.path();
        let name = revision_dir.file_name().to_string_lossy().to_string();
        if revision_path.is_dir()
            && !indexed.contains(&name)
            && tree_is_stale(&revision_path, ORPHAN_AGE)
        {
            orphan_revisions.push(revision_path);
        }
    }
}

/// The unused, stale object files under the save object store.
struct UnusedObjects
{
    count: usize,
    bytes: u64,
    paths: Vec<PathBuf>,
}

fn collect_unused_objects(
    objects_root: &Path,
    used: &BTreeSet<String>,
) -> UnusedObjects
{
    let mut objects = 0usize;
    let mut bytes = 0u64;
    let mut unused = Vec::new();
    let Ok(entries) = fs::read_dir(objects_root) else {
        return UnusedObjects { count: objects, bytes, paths: unused };
    };
    for entry in entries.flatten()
    {
        let path = entry.path();
        if !path.is_file()
        {
            continue;
        }
        objects += 1;
        let name = path
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_string();
        if used.contains(&name)
        {
            continue;
        }
        // A capture stores its objects before its revision reaches the index;
        // a fresh object may belong to a live writer.
        if !tree_is_stale(&path, ORPHAN_AGE)
        {
            continue;
        }
        bytes += fs::metadata(&path)
            .map(|metadata| metadata.len())
            .unwrap_or(0);
        unused.push(path);
    }
    return UnusedObjects { count: objects, bytes, paths: unused };
}

pub(crate) fn profile_save_set(profile: &ProfileJson) -> Option<String>
{
    return profile
        .extra
        .get("save_set")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string)
        .filter(|name| !name.trim().is_empty());
}

/// Bind a profile to a save set, refusing one whose active revision is
/// machine state rather than save files.
fn bind_profile_save_set(
    profile: &mut ProfileJson,
    game_root: &Path,
    set: &str,
) -> Result<(), AppError>
{
    let name = safe_name(set);
    // A set whose active revision is machine state (emulator/XVPE/
    // input-lab) cannot be materialized into a save root. Refuse the
    // binding instead of letting the next launch fail.
    let index = read_save_set_index(game_root, &name)?;
    if let Some(active) = index.active.as_deref()
        && let Some(revision) =
            index.revisions.iter().find(|revision| revision.id == active)
    {
        let provider = revision
            .capture_provider
            .as_deref()
            .unwrap_or("save-file");
        if let Some(descriptor) =
            super::capture_bridge::capture_provider_descriptor(provider)
            && !descriptor.file_state
        {
            return Err(AppError::Usage(format!(
                "save set `{name}` active revision `{active}` was captured by `{}` and \
                 does not represent save files; it cannot be bound as a play set. \
                 Branch or capture a save-file revision and make it active first.",
                descriptor.kind
            )));
        }
    }
    profile.extra.insert(
        "save_set".to_string(),
        serde_json::Value::String(name),
    );
    return Ok(());
}

pub(crate) fn set_profile_save_set(
    game_root: &Path,
    profile_name: &str,
    set: Option<&str>,
) -> Result<(), AppError>
{
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    match set
    {
        Some(set) =>
        {
            bind_profile_save_set(&mut profile, game_root, set)?;
        }
        None =>
        {
            profile.extra.remove("save_set");
        }
    }
    return write_profile_json(game_root, &profile);
}

/// The implicit vault an environment launch uses before the user binds a set.
/// It is a normal save set: it can be unbound, shared or branched like any
/// other, and nothing else keys off the name.
pub(crate) fn default_vault_name(profile_name: &str) -> String
{
    return format!("vault-{}", safe_name(profile_name));
}

/// Resolve the save set an environment launch should run in. A profile's bound
/// set wins. Otherwise the default vault is created from the current live saves
/// exactly once and bound; later launches reuse it instead of re-inheriting
/// whatever happens to be live.
pub(crate) fn ensure_environment_vault(
    game_root: &Path,
    profile_name: &str,
    roots: &[SaveRootSource<'_>],
) -> Result<(String, bool), AppError>
{
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{}.json", safe_name(profile_name)));
    let profile = read_profile_json(&profile_path)?;
    if let Some(set) = profile_save_set(&profile)
    {
        return Ok((set, false));
    }
    let name = default_vault_name(profile_name);
    if save_set_exists(game_root, &name)
    {
        set_profile_save_set(game_root, profile_name, Some(&name))?;
        return Ok((name, false));
    }
    create_save_set(
        game_root,
        &name,
        Some("Default vault for environment launches"),
        NewSaveSetSource::Live(roots),
    )?;
    set_profile_save_set(game_root, profile_name, Some(&name))?;
    return Ok((name, true));
}

/// Branch a new save set from one revision of an existing set.
pub(crate) struct BranchSaveSet<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) from: &'a str,
    pub(crate) revision: &'a str,
    pub(crate) new_name: &'a str,
    pub(crate) description: Option<&'a str>,
}

pub(crate) fn branch_save_set(request: BranchSaveSet<'_>) -> Result<SaveSetSummary, AppError>
{
    return create_save_set(
        request.game_root,
        request.new_name,
        request.description,
        NewSaveSetSource::FromSet {
            set: request.from,
            revision: Some(request.revision),
        },
    );
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the save set under judgment is what these name.
    const SAMPLE_FILE_COUNT: usize = 2;
    const SAMPLE_AGE_SECS: u64 = 2 * 24 * 60 * 60;
    const SAMPLE_MONEY: i32 = 5_000;
    const SAMPLE_MISSIONS: u32 = 12;
    const SAMPLE_SLOT: u8 = 2;
    const SHA256_BYTES: usize = 32;
    const MD5_BYTES: usize = 16;
    const OLD_MONEY: i32 = 100;
    const OLD_MISSIONS: u32 = 5;
    const NEW_MONEY: i32 = 200;
    const NEW_MISSIONS: u32 = 6;

    static NEXT_FIXTURE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

    fn fixture() -> PathBuf
    {
        let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-save-sets-{}-{}-{}",
            std::process::id(),
            unix_now(),
            unique
        ));
        fs::create_dir_all(&root).expect("create fixture");
        return root;
    }

    fn write_save(root: &Path, name: &str, body: &[u8])
    {
        fs::create_dir_all(root).expect("create save root");
        fs::write(root.join(name), body).expect("write save");
    }

    #[test]
    fn creates_captures_and_materializes_a_set()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"one");
        write_save(&live, "GTASAsf2.b", b"two");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        let created = create_save_set(
            &root,
            "main",
            Some("main campaign"),
            NewSaveSetSource::Live(&roots),
        )
        .expect("create");
        assert_eq!(created.revisions, 1);

        // A capture reflects a deletion but the old revision keeps the file.
        fs::remove_file(live.join("GTASAsf2.b")).expect("delete save");
        write_save(&live, "GTASAsf1.b", b"one-updated");
        let captured = capture_save_set(CaptureRequest {
            game_root: &root,
            name: "main",
            roots: &roots,
            reason: "after a session",
            source: "session",
            make_active: true,
            options: CaptureOptions::default(),
        })
            .expect("capture");
        assert_eq!(captured.file_count, 1);
        let index = read_save_set_index(&root, "main").expect("index");
        let first = &index.revisions[0];
        assert_eq!(first.file_count, SAMPLE_FILE_COUNT);
        // Content lives in the shared object store, not per-revision copies.
        assert!(save_objects_root(&root).is_dir());
        assert!(!revision_directory(&root, "main", &first.id)
            .join("roots")
            .exists());

        // Materialize the first revision into a different root.
        let target = root.join("target");
        let target_roots = [SaveRootSource {
            label: "saves",
            path: &target,
        }];
        materialize_revision(&root, "main", &first.id, &target_roots).expect("materialize");
        assert_eq!(fs::read(target.join("GTASAsf2.b")).expect("read"), b"two");
        assert_eq!(fs::read(target.join("GTASAsf1.b")).expect("read"), b"one");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn supports_multiple_roots()
    {
        let root = fixture();
        let first = root.join("first");
        let second = root.join("second");
        write_save(&first, "a.save", b"one");
        write_save(&second, "b.save", b"two");
        let roots = [
            SaveRootSource {
                label: "first",
                path: &first,
            },
            SaveRootSource {
                label: "second",
                path: &second,
            },
        ];
        create_save_set(&root, "pair", None, NewSaveSetSource::Live(&roots)).expect("create");
        let index = read_save_set_index(&root, "pair").expect("index");
        let active = find_revision(&index, None).expect("active");
        assert_eq!(active.roots.len(), SAMPLE_FILE_COUNT);
        assert_eq!(active.roots[0].label, "first");
        assert_eq!(active.roots[1].label, "second");

        let target_first = root.join("target-first");
        let target_second = root.join("target-second");
        let targets = [
            SaveRootSource {
                label: "first",
                path: &target_first,
            },
            SaveRootSource {
                label: "second",
                path: &target_second,
            },
        ];
        materialize_revision(&root, "pair", &active.id, &targets).expect("materialize");
        assert_eq!(fs::read(target_first.join("a.save")).expect("read"), b"one");
        assert_eq!(fs::read(target_second.join("b.save")).expect("read"), b"two");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn materialize_pairs_roots_by_label_when_reordered()
    {
        let root = fixture();
        let first = root.join("first");
        let second = root.join("second");
        write_save(&first, "a.save", b"one");
        write_save(&second, "b.save", b"two");
        let roots = [
            SaveRootSource {
                label: "first",
                path: &first,
            },
            SaveRootSource {
                label: "second",
                path: &second,
            },
        ];
        create_save_set(&root, "pair", None, NewSaveSetSource::Live(&roots)).expect("create");
        let index = read_save_set_index(&root, "pair").expect("index");
        let active = find_revision(&index, None).expect("active");

        let target_first = root.join("target-first");
        let target_second = root.join("target-second");
        // Supplied in the opposite order; labels decide the pairing.
        let targets = [
            SaveRootSource {
                label: "second",
                path: &target_second,
            },
            SaveRootSource {
                label: "first",
                path: &target_first,
            },
        ];
        materialize_revision(&root, "pair", &active.id, &targets).expect("materialize");
        assert_eq!(fs::read(target_first.join("a.save")).expect("read"), b"one");
        assert_eq!(fs::read(target_second.join("b.save")).expect("read"), b"two");
        assert!(!target_first.join("b.save").exists());
        assert!(!target_second.join("a.save").exists());
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn identical_files_share_an_object_and_gc_keeps_referenced_objects()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "a.save", b"same");
        write_save(&live, "b.save", b"same");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).expect("create");
        let object_count = fs::read_dir(save_objects_root(&root))
            .expect("objects")
            .count();
        assert_eq!(object_count, 1);

        // An unreferenced object older than the grace period is reported and
        // removed; the used one stays.
        let orphan = save_object_path(&root, "deadbeef");
        fs::write(&orphan, b"orphan").expect("orphan");
        fs::File::options()
            .write(true)
            .open(&orphan)
            .expect("open orphan")
            .set_modified(std::time::SystemTime::now() - Duration::from_secs(SAMPLE_AGE_SECS))
            .expect("age orphan");
        let dry = prune_save_objects(&root, DryRun::Check).expect("dry run");
        assert_eq!(dry.removed, 0);
        assert_eq!(dry.objects, SAMPLE_FILE_COUNT);
        let pruned = prune_save_objects(&root, DryRun::Apply).expect("prune");
        assert_eq!(pruned.removed, 1);
        assert!(!orphan.exists());
        let remaining = fs::read_dir(save_objects_root(&root))
            .expect("objects")
            .count();
        assert_eq!(remaining, 1);
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn object_gc_keeps_the_objects_of_a_capture_still_in_flight()
    {
        // A capture stores its objects before its revision reaches the index.
        // GC treated every object no indexed revision names as unused, so one
        // running alongside a session end trashed the new objects and the
        // revision committed pointing at missing files. Fresh orphan revision
        // directories were already kept for a live writer; their objects must
        // be too, including an old object the capture reuses.
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"indexed");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).expect("create");

        let fresh_source = root.join("in-flight.b");
        fs::write(&fresh_source, b"new progress").expect("write source");
        let fresh_hash = sha256_file(&fresh_source).expect("hash");
        ensure_save_object(&root, &fresh_source, &fresh_hash).expect("store a fresh object");

        let reused_source = root.join("reused.b");
        fs::write(&reused_source, b"older content").expect("write source");
        let reused_hash = sha256_file(&reused_source).expect("hash");
        ensure_save_object(&root, &reused_source, &reused_hash).expect("store");
        let object_path = save_object_path(&root, &reused_hash);
        fs::File::options()
            .write(true)
            .open(object_path)
            .expect("open object")
            .set_modified(std::time::SystemTime::now() - Duration::from_secs(SAMPLE_AGE_SECS))
            .expect("age the object");
        ensure_save_object(&root, &reused_source, &reused_hash).expect("the capture reuses it");

        prune_save_objects(&root, DryRun::Apply).expect("gc alongside the capture");

        assert!(save_object_path(&root, &fresh_hash).is_file(), "the fresh object is kept");
        assert!(save_object_path(&root, &reused_hash).is_file(), "the reused object is kept");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn imports_a_runtime_snapshot_as_a_labelled_revision()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"live");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).expect("create");
        let snapshot = root.join("runtime-snapshot");
        fs::create_dir_all(&snapshot).expect("snapshot");
        fs::write(snapshot.join("GTASAsf1.b"), b"checkpoint").expect("file");
        let imported = import_save_revision(ImportSaveRevision {
            game_root: &root,
            save_set: "main",
            source_root: &snapshot,
            reason: "runtime checkpoint",
            source_label: "runtime",
            label: Some("Before Mission 12"),
            tags: &["checkpoint".to_string()],
            provider: Some("runtime"),
            format: Some("mission-checkpoint"),
            make_active: true,
        })
        .expect("import");
        assert_eq!(imported.source, "runtime");
        assert_eq!(imported.label.as_deref(), Some("Before Mission 12"));
        assert_eq!(imported.capture_provider.as_deref(), Some("runtime"));
        assert_eq!(imported.capture_format.as_deref(), Some("mission-checkpoint"));
        let index = read_save_set_index(&root, "main").expect("index");
        assert_eq!(index.active.as_deref(), Some(imported.id.as_str()));

        let target = root.join("target");
        let targets = [SaveRootSource {
            label: "saves",
            path: &target,
        }];
        materialize_revision(&root, "main", &imported.id, &targets).expect("materialize");
        assert_eq!(fs::read(target.join("GTASAsf1.b")).expect("read"), b"checkpoint");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn rejects_an_unknown_capture_provider()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"live");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).expect("create");
        let snapshot = root.join("snapshot");
        fs::create_dir_all(&snapshot).expect("snapshot");
        fs::write(snapshot.join("GTASAsf1.b"), b"checkpoint").expect("file");
        let error = import_save_revision(ImportSaveRevision {
            game_root: &root,
            save_set: "main",
            source_root: &snapshot,
            reason: "unknown provider",
            source_label: "bogus",
            label: None,
            tags: &[],
            provider: Some("bogus"),
            format: None,
            make_active: false,
        })
        .expect_err("unknown provider must be refused");
        assert!(
            matches!(error, AppError::Usage(ref message) if message.contains("unknown capture provider")),
            "{error}"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn captures_semantic_metadata_from_a_valid_save()
    {
        let root = fixture();
        let live = root.join("live");
        fs::create_dir_all(&live).expect("live");
            let sample_save_bytes_value_9 = 
            super::super::save_inspect::sample_save_bytes(SAMPLE_MONEY, SAMPLE_MISSIONS);
        fs::write(
            live.join("GTASAsf2.b"),sample_save_bytes_value_9,
        )
        .expect("save file");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).expect("create");
        let index = read_save_set_index(&root, "main").expect("index");
        let metadata = index.revisions[0]
            .save_metadata
            .as_ref()
            .expect("save metadata");
        assert!(metadata.checksum_ok);
        assert_eq!(metadata.money, Some(i64::from(SAMPLE_MONEY)));
        assert_eq!(metadata.missions, Some(SAMPLE_MISSIONS));
        assert_eq!(metadata.slot, Some(SAMPLE_SLOT));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn links_an_external_artifact_to_a_revision()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"one");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).expect("create");
        let revision = read_save_set_index(&root, "main").expect("index").revisions[0]
            .id
            .clone();
        let recording = root.join("input-recording.json");
        fs::write(&recording, br#"{"events":[]}"#).expect("recording");
        let artifact = link_save_artifact(
            &SaveRevisionTarget {
                game_root: &root,
                set: "main",
                revision_id: &revision,
            },
            &SaveArtifactLink {
                provider: "input-lab",
                format: Some("events"),
                path: &recording,            },
        )
        .expect("link");
        assert_eq!(artifact.provider, "input-lab");
        assert_eq!(artifact.format.as_deref(), Some("events"));
        assert!(artifact.sha256.starts_with("sha256:"));
        let again = link_save_artifact(
            &SaveRevisionTarget {
                game_root: &root,
                set: "main",
                revision_id: &revision,
            },
            &SaveArtifactLink {
                provider: "input-lab",
                format: Some("events"),
                path: &recording,            },
        )
        .expect("duplicate link");
        assert_eq!(again, artifact);
        let index = read_save_set_index(&root, "main").expect("index");
        assert_eq!(index.revisions[0].linked_artifacts.len(), 1);

        // Re-recording the artifact in place updates the stored hash instead of
        // returning the stale one or adding a duplicate.
        fs::write(&recording, br#"{"events":[1]}"#).expect("re-record");
        let relinked = link_save_artifact(
            &SaveRevisionTarget {
                game_root: &root,
                set: "main",
                revision_id: &revision,
            },
            &SaveArtifactLink {
                provider: "input-lab",
                format: Some("events"),
                path: &recording,            },
        )
        .expect("re-link");
        assert_ne!(relinked.sha256, artifact.sha256);
        let index = read_save_set_index(&root, "main").expect("index");
        assert_eq!(index.revisions[0].linked_artifacts.len(), 1);
        assert_eq!(index.revisions[0].linked_artifacts[0].sha256, relinked.sha256);
        let error = link_save_artifact(
            &SaveRevisionTarget {
                game_root: &root,
                set: "main",
                revision_id: &revision,
            },
            &SaveArtifactLink {
                provider: "nonsense",
                format: None,
                path: &recording,            },
        )
        .expect_err("unknown provider");
        assert!(format!("{error}").contains("unknown artifact provider"));

        assert!(
            unlink_save_artifact(
            &SaveRevisionTarget {
                game_root: &root,
                set: "main",
                revision_id: &revision,
            },
            &SaveArtifactKey {
                provider: "input-lab",
                path: &recording,
            },
        )
                .expect("unlink")
        );
        let index = read_save_set_index(&root, "main").expect("index");
        assert!(index.revisions[0].linked_artifacts.is_empty());
        assert!(recording.is_file(), "the artifact itself is kept");
        let again =
            unlink_save_artifact(
            &SaveRevisionTarget {
                game_root: &root,
                set: "main",
                revision_id: &revision,
            },
            &SaveArtifactKey {
                provider: "input-lab",
                path: &recording,
            },
        )
                .expect_err("already unlinked");
        assert!(format!("{again}").contains("has no"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn imports_a_single_emulator_state_file_as_a_machine_state_revision()
    {
        use std::io::Write;
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"one");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots))
            .expect("set");
        let state = root.join("game.p2s");
        let file = fs::File::create(&state).expect("state file");
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        writer
            .start_file("PCSX2 Savestate Version.id", options)
            .expect("version entry");
        writer.write_all(b"2.0").expect("version");
        writer
            .start_file("eeMemory.bin", options)
            .expect("memory entry");
        writer.write_all(&[0u8; SHA256_BYTES]).expect("memory");
        writer.finish().expect("finish state");
        let original = fs::read(&state).expect("state bytes");

        let revision = import_save_revision(ImportSaveRevision {
            game_root: &root,
            save_set: "main",
            source_root: &state,
            reason: "emulator checkpoint",
            source_label: "emulator",
            label: Some("before the chase"),
            tags: &["emulator".to_string()],
            provider: Some("emulator"),
            format: None,
            make_active: true,
        })
        .expect("import emulator state");
        assert_eq!(revision.capture_provider.as_deref(), Some("emulator"));
        assert_eq!(revision.capture_format.as_deref(), Some("pcsx2-p2s"));
        assert_eq!(revision.file_count, 1);
        assert_eq!(revision.roots[0].files[0].path, "game.p2s");
        let index = read_save_set_index(&root, "main").expect("index");
        assert_eq!(index.active.as_deref(), Some(revision.id.as_str()));
        assert_eq!(fs::read(&state).expect("state after"), original);
        let staging = state_directory(&root).join("import-staging");
        assert_eq!(
            fs::read_dir(&staging).map(|entries| entries.count()).unwrap_or(0),
            0,
            "the staging copy is removed after its objects are stored"
        );

        // A corrupt state is refused before anything is stored, and a
        // save-file/link artifact cannot masquerade as a one-file revision.
        let bad = root.join("bad.p2s");
        fs::write(&bad, b"not a zip").expect("bad state");
        assert!(
            import_save_revision(ImportSaveRevision {
                game_root: &root,
                save_set: "main",
                source_root: &bad,
                reason: "bad",
                source_label: "emulator",
                label: None,
                tags: &[],
                provider: Some("emulator"),
                format: None,
                make_active: false,
            })
            .is_err()
        );
        let trace = root.join("run.toml");
        fs::write(&trace, b"profile = \"Gamepad\"\narrivals = []\n").expect("trace");
        let error = import_save_revision(ImportSaveRevision {
            game_root: &root,
            save_set: "main",
            source_root: &trace,
            reason: "trace",
            source_label: "input-lab",
            label: None,
            tags: &[],
            provider: Some("input-lab"),
            format: Some("xvpe-input-trace"),
            make_active: false,
        })
        .expect_err("an input recording is a linked artifact");
        assert!(format!("{error}").contains("single file"), "{error}");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn validates_declared_artifact_formats_before_linking()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"one");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).expect("create");
        let revision = read_save_set_index(&root, "main").expect("index").revisions[0]
            .id
            .clone();
        let trace = root.join("run.toml");
        fs::write(
            &trace,
            "profile = \"Gamepad\"\n[[arrivals]]\nat = \"1\"\n[arrivals.token]\nJump = {}\n",
        )
        .expect("trace");
        let artifact = link_save_artifact(
            &SaveRevisionTarget {
                game_root: &root,
                set: "main",
                revision_id: &revision,
            },
            &SaveArtifactLink {
                provider: "input-lab",
                format: Some("xvpe-input-trace"),
                path: &trace,            },
        )
        .expect("valid trace");
        assert_eq!(artifact.format_valid, Some(true));
        assert!(artifact.format_notes.is_empty());
        let stored = read_save_set_index(&root, "main").expect("index");
        assert_eq!(
            stored.revisions[0].linked_artifacts[0].format.as_deref(),
            Some("xvpe-input-trace")
        );

        let broken = root.join("broken.toml");
        fs::write(
            &broken,
            "profile = \"Gamepad\"\n[[arrivals]]\nat = \"2\"\n[arrivals.token]\nJump = {}\n[[arrivals]]\nat = \"1\"\n[arrivals.token]\nFire = {}\n",
        )
        .expect("broken trace");
        let error = link_save_artifact(
            &SaveRevisionTarget {
                game_root: &root,
                set: "main",
                revision_id: &revision,
            },
            &SaveArtifactLink {
                provider: "input-lab",
                format: Some("xvpe-input-trace"),
                path: &broken,            },
        )
        .expect_err("backwards trace");
        assert!(format!("{error}").contains("backwards"), "{error}");

        use std::io::Write;
        let state = root.join("game.p2s");
        let file = fs::File::create(&state).expect("state file");
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        writer
            .start_file("PCSX2 Savestate Version.id", options)
            .expect("version entry");
        writer.write_all(b"2.0").expect("version");
        writer
            .start_file("eeMemory.bin", options)
            .expect("memory entry");
        writer.write_all(&[0u8; MD5_BYTES]).expect("memory");
        writer.finish().expect("finish state");
        let artifact = link_save_artifact(
            &SaveRevisionTarget {
                game_root: &root,
                set: "main",
                revision_id: &revision,
            },
            &SaveArtifactLink {
                provider: "emulator",
                format: None,
                path: &state,            },
        )
        .expect("emulator state");
        assert_eq!(artifact.format.as_deref(), Some("pcsx2-p2s"));
        assert_eq!(artifact.format_valid, Some(true));
        assert!(
            artifact
                .format_notes
                .iter()
                .any(|note| note.contains("validated PCSX2")),
            "{:?}",
            artifact.format_notes
        );
        assert!(
            artifact
                .format_notes
                .iter()
                .any(|note| note.contains("opaque machine state")),
            "{:?}",
            artifact.format_notes
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn machine_state_revisions_are_import_only_and_never_restored()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"live");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).expect("create");
        let snapshot = root.join("emulator-state");
        fs::create_dir_all(&snapshot).expect("snapshot");
        fs::write(snapshot.join("state.bin"), b"machine").expect("state");
        let revision = import_save_revision(ImportSaveRevision {
            game_root: &root,
            save_set: "main",
            source_root: &snapshot,
            reason: "emulator state",
            source_label: "emulator",
            label: None,
            tags: &[],
            provider: Some("emulator"),
            format: Some("pcsx2"),
            make_active: true,
        })
        .expect("import emulator state");
        let target = root.join("target");
        fs::create_dir_all(&target).expect("target");
        fs::write(target.join("GTASAsf1.b"), b"live save").expect("live save");
        let error = materialize_revision(
            &root,
            "main",
            &revision.id,
            &[SaveRootSource {
                label: "saves",
                path: &target,
            }],
        )
        .expect_err("machine state is not a save-file restore");
        assert!(
            format!("{error}").contains("does not represent save files"),
            "{error}"
        );
        assert_eq!(
            fs::read(target.join("GTASAsf1.b")).expect("live save"),
            b"live save",
            "the save root is untouched"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn gc_moves_an_unindexed_old_revision_directory_to_trash()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"one");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).expect("create");
        let orphan = revision_directory(&root, "main", "interrupted-capture");
        fs::create_dir_all(orphan.join("roots").join("0")).expect("orphan dir");
        let file = orphan.join("roots").join("0").join("GTASAsf9.b");
        fs::write(&file, b"partial").expect("orphan file");
        fs::File::options()
            .write(true)
            .open(&file)
            .expect("open orphan")
            .set_modified(SystemTime::now() - Duration::from_secs(SAMPLE_AGE_SECS))
            .expect("age orphan");
        let indexed = read_save_set_index(&root, "main").expect("index").revisions[0]
            .id
            .clone();

        let report = prune_save_objects(&root, DryRun::Apply).expect("prune");
        assert_eq!(report.orphan_revisions, 1);
        assert!(!orphan.exists());
        assert!(
            revision_directory(&root, "main", &indexed).exists(),
            "an indexed revision is never touched"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_corrupt_object_refuses_before_touching_the_target()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"one");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).expect("create");
        let index = read_save_set_index(&root, "main").expect("index");
        let revision = &index.revisions[0];
        let object = save_object_path(&root, &revision.roots[0].files[0].sha256);
        fs::write(&object, b"corrupted").expect("corrupt the object store copy");

        let target = root.join("target");
        fs::create_dir_all(&target).expect("target");
        fs::write(target.join("GTASAsf1.b"), b"existing").expect("existing save");
        fs::write(target.join("keep.txt"), b"unrelated").expect("unrelated file");
        let error = materialize_revision(
            &root,
            "main",
            &revision.id,
            &[SaveRootSource {
                label: "saves",
                path: &target,
            }],
        )
        .expect_err("a corrupt object must refuse the restore");
        assert!(
            format!("{error}").contains("does not match its manifest hash"),
            "{error}"
        );
        assert_eq!(
            fs::read(target.join("GTASAsf1.b")).expect("existing save"),
            b"existing",
            "the target is untouched when preflight fails"
        );
        assert!(
            target.join("keep.txt").exists(),
            "nothing is deleted before every source is verified"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn materializes_a_legacy_revision_that_predates_the_object_store()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"legacy");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).expect("create");
        let index = read_save_set_index(&root, "main").expect("index");
        let revision = index.revisions[0].clone();
        // Simulate an older revision: files under roots/, no object.
        let object = save_object_path(&root, &revision.roots[0].files[0].sha256);
        fs::remove_file(&object).expect("remove object");
        let legacy = revision_directory(&root, "main", &revision.id)
            .join("roots")
            .join("0");
        fs::create_dir_all(&legacy).expect("legacy dir");
        fs::write(legacy.join("GTASAsf1.b"), b"legacy").expect("legacy file");
        let target = root.join("target");
        let targets = [SaveRootSource {
            label: "saves",
            path: &target,
        }];
        materialize_revision(&root, "main", &revision.id, &targets).expect("materialize");
        assert_eq!(
            fs::read(target.join("GTASAsf1.b")).expect("read"),
            b"legacy"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn revision_labels_are_user_metadata_and_do_not_follow_branches()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"one");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).expect("create");
        let index = read_save_set_index(&root, "main").expect("index");
        let revision = index.active.clone().expect("active");
        let labelled = label_save_revision(
            &SaveRevisionTarget {
                game_root: &root,
                set: "main",
                revision_id: &revision,
            },
            &RevisionLabel {
                label: Some("Before Mission 12"),
                tags: &["mission".to_string(), "checkpoint".to_string()],
                clear: false,
            },
        )
        .expect("label");
        assert_eq!(labelled.label.as_deref(), Some("Before Mission 12"));
        assert_eq!(labelled.tags, vec!["mission", "checkpoint"]);
        branch_save_set(BranchSaveSet {
            game_root: &root,
            from: "main",
            revision: &revision,
            new_name: "branch",
            description: None,
        })
        .expect("branch");
        let branch = read_save_set_index(&root, "branch").expect("branch index");
        assert!(branch.revisions[0].label.is_none());
        assert!(branch.revisions[0].tags.is_empty());
        let cleared = label_save_revision(
            &SaveRevisionTarget {
                game_root: &root,
                set: "main",
                revision_id: &revision,
            },
            &RevisionLabel {
                label: None,
                tags: &[],
                clear: true,
            },
        )
        .expect("clear");
        assert!(cleared.label.is_none());
        assert!(cleared.tags.is_empty());
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn profiles_share_a_set_and_can_bind_another()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"one");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).expect("main");
        create_save_set(&root, "alt", None, NewSaveSetSource::Live(&roots)).expect("alt");
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).expect("profiles");
        for name in ["p1", "p2"]
        {
            fs::write(
                profiles.join(format!("{name}.json")),
                format!(r#"{{"version":1,"name":"{name}","mods":[]}}"#),
            )
            .expect("write profile");
        }
        set_profile_save_set(&root, "p1", Some("main")).expect("bind p1");
        set_profile_save_set(&root, "p2", Some("main")).expect("bind p2");
        let p1 = read_profile_json(&profiles.join("p1.json")).expect("read p1");
        let p2 = read_profile_json(&profiles.join("p2.json")).expect("read p2");
        assert_eq!(profile_save_set(&p1).as_deref(), Some("main"));
        assert_eq!(profile_save_set(&p2).as_deref(), Some("main"));
        // One profile can switch sets without affecting the other.
        set_profile_save_set(&root, "p1", Some("alt")).expect("rebind");
        let p1 = read_profile_json(&profiles.join("p1.json")).expect("read p1");
        let p2 = read_profile_json(&profiles.join("p2.json")).expect("read p2");
        assert_eq!(profile_save_set(&p1).as_deref(), Some("alt"));
        assert_eq!(profile_save_set(&p2).as_deref(), Some("main"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn branches_a_revision_and_reports_external_differences()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"one");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).expect("create");
        let index = read_save_set_index(&root, "main").expect("index");
        let revision = index.active.clone().expect("active");
        branch_save_set(BranchSaveSet {
            game_root: &root,
            from: "main",
            revision: &revision,
            new_name: "branch",
            description: None,
        })
        .expect("branch");
        let branch = read_save_set_index(&root, "branch").expect("branch index");
        assert_eq!(branch.revisions.len(), 1);
        assert_eq!(branch.revisions[0].source, "branch");
        assert_eq!(branch.revisions[0].parent.as_deref(), Some(revision.as_str()));

        write_save(&live, "GTASAsf1.b", b"changed-outside");
        write_save(&live, "GTASAsf9.b", b"new-outside");
        let expected = index.last_live.expect("last live");
        let actual = manifest_for_roots(&roots).expect("actual");
        let differences = manifest_differences(&expected, &actual);
        assert!(differences.iter().any(|line| line.contains("changed outside")));
        assert!(differences.iter().any(|line| line.contains("added outside")));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    fn write_profile(root: &Path, name: &str)
    {
        let profiles = state_directory(root).join("profiles");
        fs::create_dir_all(&profiles).expect("profiles");
        fs::write(
            profiles.join(format!("{name}.json")),
            format!(r#"{{"version":1,"name":"{name}","mods":[]}}"#),
        )
        .expect("profile");
    }

    #[test]
    fn first_environment_launch_inherits_live_once_then_reuses_the_vault()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"pre");
        write_profile(&root, "p");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        let (name, created) =
            ensure_environment_vault(&root, "p", &roots).expect("vault");
        assert_eq!(name, default_vault_name("p"));
        assert!(created);
        let index = read_save_set_index(&root, &name).expect("index");
        assert_eq!(index.revisions.len(), 1);
        assert_eq!(index.revisions[0].file_count, 1);
        let profile = read_profile_json(&state_directory(&root).join("profiles").join("p.json"))
            .expect("profile");
        assert_eq!(profile_save_set(&profile).as_deref(), Some(name.as_str()));

        // The second launch must not inherit the changed live saves again.
        write_save(&live, "GTASAsf1.b", b"changed");
        write_save(&live, "GTASAsf2.b", b"new");
        let (again, created_again) =
            ensure_environment_vault(&root, "p", &roots).expect("reuse");
        assert_eq!(again, name);
        assert!(!created_again);
        let index = read_save_set_index(&root, &name).expect("index");
        assert_eq!(index.revisions.len(), 1);
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn diff_reports_semantic_save_progress()
    {
        let root = fixture();
        let live = root.join("live");
        fs::create_dir_all(&live).expect("live");
            let sample_save_bytes_value_8 = 
            super::super::save_inspect::sample_save_bytes(OLD_MONEY, OLD_MISSIONS);
        fs::write(
            live.join("GTASAsf2.b"),sample_save_bytes_value_8,
        )
        .expect("first save");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).expect("create");
        let first = read_save_set_index(&root, "main").expect("index").revisions[0]
            .id
            .clone();
            let sample_save_bytes_value_7 = 
            super::super::save_inspect::sample_save_bytes(NEW_MONEY, NEW_MISSIONS);
        fs::write(
            live.join("GTASAsf2.b"),sample_save_bytes_value_7,
        )
        .expect("second save");
        let second = capture_save_set(CaptureRequest {
            game_root: &root,
            name: "main",
            roots: &roots,
            reason: "progress",
            source: "session",
            make_active: true,
            options: CaptureOptions::default(),
        })
            .expect("capture");
        let diff = diff_save_revisions(&root, "main", &first, &second.id).expect("diff");
        assert_eq!(
            diff.from_save.as_ref().and_then(|save| save.money),
            Some(i64::from(OLD_MONEY))
        );
        assert_eq!(diff.to_save.as_ref().and_then(|save| save.money), Some(i64::from(NEW_MONEY)));
        assert_eq!(
            diff.to_save.as_ref().and_then(|save| save.missions),
            Some(NEW_MISSIONS)
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_capture_interrupted_before_its_index_entry_can_be_retried()
    {
        // A session's capture id is fixed (`pending_capture_id`). A capture
        // that failed or was interrupted after creating its revision directory
        // but before the index recorded it left the directory behind, and
        // every retry with that id failed "save revision directory already
        // exists", so ending or recovering the session was blocked until gc
        // swept the orphan a day later.
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"one");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).expect("create");
        let orphan = revision_directory(&root, "main", "session-main-1");
        fs::create_dir_all(&orphan).expect("leave an interrupted capture's directory");
        write_save(&live, "GTASAsf1.b", b"progress");

        let revision = capture_save_set_with_options(CaptureRequest {
            game_root: &root,
            name: "main",
            roots: &roots,
            reason: "managed session end",
            source: "session",
            make_active: true,
            options: CaptureOptions {
                parent_override: None,
                revision_id: Some("session-main-1"),
            },
        })
        .expect("the retried capture succeeds");
        assert_eq!(revision.id, "session-main-1");
        assert!(orphan.join("revision.json").is_file(), "the revision is written in full");
        let index = read_save_set_index(&root, "main").expect("index");
        assert_eq!(index.active.as_deref(), Some("session-main-1"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn an_explicit_capture_id_is_idempotent_until_the_saves_change()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"one");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).expect("create");
        let capture = |id: &str| {
            capture_save_set_with_options(CaptureRequest {
                game_root: &root,
                name: "main",
                roots: &roots,
                reason: "managed session end",
                source: "session",
                make_active: true,
                options: CaptureOptions {
                    parent_override: None,
                    revision_id: Some(id),
                },
            })
            .expect("capture")
        };
        let first = capture("session-main-1");
        assert_eq!(first.id, "session-main-1");
        let before = read_save_set_index(&root, "main")
            .expect("index")
            .revisions
            .len();
        let again = capture("session-main-1");
        assert_eq!(again.id, first.id, "the same capture is adopted");
        assert_eq!(
            read_save_set_index(&root, "main")
                .expect("index")
                .revisions
                .len(),
            before,
            "adopting does not append a duplicate revision"
        );

        write_save(&live, "GTASAsf1.b", b"progress after the crash");
        let newer = capture("session-main-1");
        assert_ne!(
            newer.id, "session-main-1",
            "changed saves must become a new revision, not overwrite history"
        );
        assert_eq!(
            read_save_set_index(&root, "main")
                .expect("index")
                .revisions
                .len(),
            before + 1
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn diffs_two_revisions_by_path()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"one");
        write_save(&live, "GTASAsf2.b", b"two");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).expect("create");
        let first = read_save_set_index(&root, "main").expect("index").revisions[0]
            .id
            .clone();
        write_save(&live, "GTASAsf1.b", b"one changed");
        fs::remove_file(live.join("GTASAsf2.b")).expect("delete");
        write_save(&live, "GTASAsf3.b", b"three");
        let second =
            capture_save_set(CaptureRequest {
            game_root: &root,
            name: "main",
            roots: &roots,
            reason: "second attempt",
            source: "session",
            make_active: true,
            options: CaptureOptions::default(),
        })
                .expect("capture");
        let diff = diff_save_revisions(&root, "main", &first, &second.id).expect("diff");
        assert_eq!(diff.files.added, 1);
        assert_eq!(diff.files.removed, 1);
        assert_eq!(diff.files.changed, 1);
        assert_eq!(diff.files.unchanged, 0);
        let root_diff = &diff.roots[0];
        assert_eq!(root_diff.label, "saves");
        assert_eq!(root_diff.added[0].path, "GTASAsf3.b");
        assert_eq!(root_diff.removed[0].path, "GTASAsf2.b");
        assert_eq!(root_diff.changed[0].path, "GTASAsf1.b");
        assert_ne!(
            root_diff.changed[0].from_sha256,
            root_diff.changed[0].to_sha256
        );

        let same = diff_save_revisions(&root, "main", &second.id, &second.id).expect("self diff");
        assert_eq!(same.files.added + same.files.removed + same.files.changed, 0);
        assert_eq!(same.files.unchanged, SAMPLE_FILE_COUNT);
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_machine_state_set_cannot_be_bound_as_a_play_set()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"live");
        write_profile(&root, "p");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).expect("create");
        let snapshot = root.join("emulator-state");
        fs::create_dir_all(&snapshot).expect("snapshot");
        fs::write(snapshot.join("state.bin"), b"machine").expect("state");
        import_save_revision(ImportSaveRevision {
            game_root: &root,
            save_set: "main",
            source_root: &snapshot,
            reason: "emulator state",
            source_label: "emulator",
            label: None,
            tags: &[],
            provider: Some("emulator"),
            format: Some("pcsx2"),
            make_active: true,
        })
        .expect("import emulator state");
        let error = set_profile_save_set(&root, "p", Some("main"))
            .expect_err("machine state cannot be a play set");
        assert!(
            format!("{error}").contains("does not represent save files"),
            "{error}"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_bound_set_wins_over_the_default_vault()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"bound");
        write_profile(&root, "p");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).expect("create");
        set_profile_save_set(&root, "p", Some("main")).expect("bind");
        let (name, created) =
            ensure_environment_vault(&root, "p", &roots).expect("bound");
        assert_eq!(name, "main");
        assert!(!created);
        assert!(!save_set_exists(&root, &default_vault_name("p")));
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
