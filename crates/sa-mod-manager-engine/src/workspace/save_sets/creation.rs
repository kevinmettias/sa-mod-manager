//! Creating a save set from live saves, empty roots or another set's revision, and branching a set from one revision.

use super::{FolderHolder, HoldingSet, Path, SaveRootSource, SaveSetIndex, AppError, manifest_for_roots, revision_from_roots, save_metadata_from_roots, store_revision, RevisionStore, SaveRootManifest, read_save_set_index, SetLock, find_revision, revision_directory, revision_id, unix_now, SaveSetSummary, safe_name, is_save_set_present, ensure_state, write_save_set_index, write_meta, SaveSetMeta, read_summary};

/// Create the first revision of a set from the live save folders.
pub(super) fn create_live_revision(
    game_root: &Path,
    name: &str,
    roots: &[SaveRootSource<'_>],
    index: &mut SaveSetIndex,
) -> Result<(), AppError>
{
        let manifests = manifest_for_roots(game_root, roots)?;
    let mut revision = revision_from_roots(
        &manifests,
        "created from live saves",
        "live",
        None,
    );
    revision.save_metadata = save_metadata_from_roots(game_root, roots);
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
    let id = revision.id.clone();
    index.active = Some(id.clone());
    index.revisions.push(revision);
    // The saves nobody held are this set's from now on. Saves another set holds
    // stay that set's, and during a session they are that session's: this set
    // has a copy of them.
    let set = HoldingSet::new(game_root, name);
    let holder = FolderHolder::find(game_root, name, roots, &manifests);
    if holder.set.is_none_or(|holder| return holder == set)
        && super::super::save_session::active_session(game_root).is_none()
    {
        FolderHolder::record(game_root, roots, Some(&set), Some(&id), &manifests)?;
    }
    index.last_live = Some(manifests);

    return Ok(());
}

/// Create the first revision of a set with empty roots.
pub(super) fn create_empty_revision(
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
pub(super) fn create_branched_revision(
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

pub enum NewSaveSetSource<'a>
{
    Live(&'a [SaveRootSource<'a>]),
    Empty(&'a [SaveRootSource<'a>]),
    FromSet { set: &'a str, revision: Option<String> },
}

pub fn create_save_set(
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
    ensure_state(game_root)?;
    let _changing = SetLock::wait_for(game_root, &name)?;
    if is_save_set_present(game_root, &name)
    {
        return Err(AppError::Usage(format!(
            "save set `{name}` already exists"
        )));
    }
    // A set of this name that was removed held its own saves, not this one's.
    FolderHolder::release(game_root, &name)?;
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

/// Branch a new save set from one revision of an existing set.
pub struct BranchSaveSet<'a>
{
    pub game_root: &'a Path,
    pub from: &'a str,
    pub revision: &'a str,
    pub new_name: &'a str,
    pub description: Option<&'a str>,
}

pub fn branch_save_set(request: BranchSaveSet<'_>) -> Result<SaveSetSummary, AppError>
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
