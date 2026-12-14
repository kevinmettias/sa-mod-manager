
/// Make `root` match the manifest: remove files the manifest does not name,
/// then copy every named file from `source_for` and verify its hash. Only files
/// are touched; unrelated directories are left in place and empty ones are not
/// removed. The player's media, which a set does not own, are neither written
/// (an earlier revision may list them) nor removed.
pub(crate) fn replace_root_from_sources(
    root: &Path,
    manifest: &SaveRootManifest,
    source_for: impl Fn(&SaveFileManifest) -> PathBuf,
) -> Result<usize, AppError>
{
    let files: Vec<&SaveFileManifest> =
        manifest.files.iter().filter(|file| !is_player_media_path(&file.path)).collect();
    // Verify every source against the manifest before touching the root. A
    // corrupt or missing object must fail the restore while the destination is
    // still the previous state, not after some files were already replaced.
    for file in &files
    {
        if !is_manifest_path_safe(&file.path)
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
    let keep: BTreeSet<&str> = files.iter().map(|file| file.path.as_str()).collect();
    if root.is_dir()
    {
        for file in collect_files_recursive(root)?
        {
            let Ok(relative) = file.strip_prefix(root) else {
                continue;
            };
            let path = normalize_path(&relative.to_string_lossy());
            if keep.contains(path.as_str()) || is_player_media_path(&path)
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
    for file in &files
    {
        let source = source_for(file);
        let destination = root.join(&file.path);
        if let Some(parent) = destination.parent()
        {
            fs::create_dir_all(parent)?;
        }
        // Players mark saves read-only to keep them; Windows refuses to
        // replace such a file, and the restore would stop half way.
        sa_mod_manager_file_system::clear_read_only(&destination)
            .with_context(|| format!("make {} writable", destination.display()))?;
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
        // A revision captured before the player's media were left out may
        // still list them; they are no save change either way.
        let expected_files: BTreeMap<&str, &str> = expected_root
            .files
            .iter()
            .filter(|file| !is_player_media_path(&file.path))
            .map(|file| (file.path.as_str(), file.sha256.as_str()))
            .collect();
        let actual_files: BTreeMap<&str, &str> = actual_root
            .files
            .iter()
            .filter(|file| !is_player_media_path(&file.path))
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

pub(crate) fn is_revision_present(game_root: &Path, set: &str, revision: &str) -> bool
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
        name,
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
        name,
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
        name,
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

pub(crate) enum NewSaveSetSource<'a>
{
    Live(&'a [SaveRootSource<'a>]),
    Empty(&'a [SaveRootSource<'a>]),
    FromSet { set: &'a str, revision: Option<String> },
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
