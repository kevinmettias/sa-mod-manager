//! Capturing the live save roots as a new revision, idempotent under a journaled revision id.

use super::{Path, SaveRootSource, SaveSetRevision, AppError, read_save_set_index, SetLock, manifest_for_roots, revision_from_roots, save_metadata_from_roots, safe_name, store_revision, RevisionStore, write_save_set_index, read_meta, unix_now, write_meta, manifests_content_equal};

/// How a capture identifies itself. `revision_id` makes a journaled capture
/// idempotent: a session records the id before capturing, so a crash between
/// the revision write and the session update adopts the existing revision
/// instead of creating a duplicate. `parent_override` records the revision a
/// managed session actually launched: the set's active revision may have moved
/// on while the game ran.
#[derive(Default)]
pub struct CaptureOptions<'a>
{
    pub(crate) parent_override: Option<&'a str>,
    pub revision_id: Option<&'a str>,
}

/// One capture: the set to write, the live roots to read, why, and how the new
/// revision identifies itself.
pub struct CaptureRequest<'a>
{
    pub game_root: &'a Path,
    pub name: &'a str,
    pub roots: &'a [SaveRootSource<'a>],
    /// Free-text reason recorded on the revision.
    pub reason: &'a str,
    /// Provider that produced the save state (`live`, `session`, ...).
    pub source: &'a str,
    /// Make the captured revision the set's active one.
    pub make_active: bool,
    pub options: CaptureOptions<'a>,
}

pub fn capture_save_set(request: CaptureRequest<'_>) -> Result<SaveSetRevision, AppError>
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
    let _changing = SetLock::wait_for(game_root, name)?;
    let mut index = read_save_set_index(game_root, name)?;
    let manifests = manifest_for_roots(game_root, roots)?;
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
        if manifests_content_equal(&existing.roots, &manifests)
        {
            return Ok(existing.clone());
        }
    }
    let mut revision = revision_from_roots(&manifests, reason, source, parent);
    revision.save_metadata = save_metadata_from_roots(game_root, roots);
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
