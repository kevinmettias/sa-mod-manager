//! Importing a directory or a single machine-state file as a revision, after its capture provider validates it.

use super::{Path, SaveSetRevision, AppError, PathBuf, inspect_artifact, state_directory, unix_now, fs, copy_file_atomic, SaveRootSource, read_save_set_index, SetLock, manifest_for_roots, revision_from_roots, save_metadata_from_roots, store_revision, RevisionStore, write_save_set_index, read_meta, write_meta};

/// Import a directory (for example a snapshot produced by a runtime hook, an
/// emulator save state or a manual export) as a revision of a set. The source
/// label is recorded so later tooling can tell provenance apart.
pub struct ImportSaveRevision<'a>
{
    pub game_root: &'a Path,
    pub save_set: &'a str,
    pub source_root: &'a Path,
    pub reason: &'a str,
    pub source_label: &'a str,
    pub label: Option<&'a str>,
    pub tags: &'a [String],
    /// What produced the snapshot: `save-file` by default, or a runtime,
    /// emulator, input-lab or xvpe provider.
    pub provider: Option<&'a str>,
    /// Provider-specific format name, when the snapshot is not a plain save.
    pub format: Option<&'a str>,
    pub make_active: bool,
}

pub fn import_save_revision(
    request: ImportSaveRevision<'_>,
) -> Result<SaveSetRevision, AppError>
{
    let provider = request
        .provider
        .map(str::trim)
        .filter(|provider| !provider.is_empty())
        .unwrap_or("save-file");
    let Some(descriptor) = super::super::capture_bridge::capture_provider_descriptor(provider)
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
        // scope: allow: the counter only makes generated names unique within this process and carries no other state
        static NEXT_STAGING: std::sync::atomic::AtomicU64 =
            std::sync::atomic::AtomicU64::new(0);
        let sequence =
            // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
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

pub(super) fn import_save_revision_from(
    request: &ImportSaveRevision<'_>,
    source_root: &Path,
    descriptor: &super::super::capture_bridge::CaptureProviderDescriptor,
    import_format: Option<String>,
) -> Result<SaveSetRevision, AppError>
{
    let roots = [SaveRootSource {
        label: "imported",
        path: source_root,
    }];
    if request.make_active
    {
        super::super::save_session::keep_play_before_moving(request.game_root, request.save_set)?;
    }
    let _changing = SetLock::wait_for(request.game_root, request.save_set)?;
    let mut index = read_save_set_index(request.game_root, request.save_set)?;
    let manifests = manifest_for_roots(request.game_root, &roots)?;
    let parent = index.active.clone();
    let mut revision = revision_from_roots(
        &manifests,
        request.reason,
        request.source_label,
        parent,
    );
    revision.save_metadata = save_metadata_from_roots(request.game_root, &roots);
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
