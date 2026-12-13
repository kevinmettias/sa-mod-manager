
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
                // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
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
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if revision_path.is_dir()
            && !indexed.contains(&name)
            && is_tree_stale(&revision_path, ORPHAN_AGE)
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
        if !is_tree_stale(&path, ORPHAN_AGE)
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
    if is_save_set_present(game_root, &name)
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
            revision: Some(request.revision.to_string()),
        },
    );
}
