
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
    if is_save_set_present(game_root, &name)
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
            create_branched_revision(game_root, &name, (set, revision.as_deref()), &mut index)?;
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
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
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
