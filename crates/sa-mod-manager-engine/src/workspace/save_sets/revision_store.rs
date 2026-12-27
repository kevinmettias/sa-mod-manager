//! Building a revision from root manifests, giving it a unique id, and writing its directory so a failed store leaves nothing behind.

use super::super::save_inspect::{SaveMetadata, SaveMetadataReader};
use super::{log_warn, unix_now, SystemTime, UNIX_EPOCH, Path, revision_directory, SaveSetRevision, SaveRootManifest, SaveRootSource, collect_files_recursive, AppError, read_save_set_index, ErrorContext, fs, ensure_objects_from_manifest, write_text_atomic};

// scope: allow: the counter only makes generated names unique within this process and carries no other state
pub(super) static NEXT_REVISION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub(super) fn revision_id() -> String
{
    return format!("rev-{}-{}", unix_now(), unique_suffix());
}

pub(super) fn unique_suffix() -> String
{
    // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
    let sequence = NEXT_REVISION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.subsec_nanos())
        .unwrap_or(0);
    return format!("{}-{}-{}", std::process::id(), nanos, sequence);
}

pub(crate) fn is_revision_present(game_root: &Path, set: &str, revision: &str) -> bool
{
    return revision_directory(game_root, set, revision)
        .join("revision.json")
        .is_file();
}

/// What a revision store reads: the revision, the manifests to record, the live
/// roots to copy, and whether the files are folded from an existing directory.
pub(super) struct RevisionStore<'a>
{
    pub(super) game_root: &'a Path,
    pub(super) revision: &'a SaveSetRevision,
    pub(super) manifests: &'a [SaveRootManifest],
    pub(super) sources: Option<&'a [SaveRootSource<'a>]>,
    pub(super) copy_from: Option<&'a Path>,
}

/// Read semantic metadata from a checksum-valid save in the captured roots,
/// selecting files by the loaded package save policy. Other games/formats yield
/// `None`, so no guessed values enter history. The metadata only describes a
/// revision: a plugin that fails is logged, and the saves are kept without it.
pub(super) fn save_metadata_from_roots(
    game_root: &Path,
    roots: &[SaveRootSource<'_>],
) -> Option<SaveMetadata>
{
    let reader = match SaveMetadataReader::for_game(game_root)
    {
        Ok(reader) => reader?,
        Err(error) =>
        {
            log_warn!("no save metadata for this revision: {error}");
            return None;
        }
    };
    let context = crate::game::GameContext::resolve(game_root);
    let save_spec = context.save_spec();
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
            let is_save = match save_spec
            {
                Some(_) => context.is_save_file_name(&name),
                None => Ok(true),
            };
            match is_save
            {
                Ok(true) =>
                {}
                Ok(false) => continue,
                Err(error) =>
                {
                    log_warn!("no save metadata for this revision: {error}");
                    return None;
                }
            }
            match reader.metadata(&file)
            {
                Ok(Some(metadata)) => return Some(metadata),
                Ok(None) =>
                {}
                Err(error) => log_warn!("save metadata of {}: {error}", file.display()),
            }
        }
    }
    return None;
}

/// Store manifests and copied files as a revision directory.
pub(super) fn store_revision(set: &str, store: &RevisionStore<'_>) -> Result<(), AppError>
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

pub(super) fn store_revision_contents(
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

pub(super) fn revision_from_roots(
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
