//! Putting the saves from before a session back without losing saves written since.

use std::collections::BTreeSet;

use super::super::save_sets::{
    CaptureOptions, CaptureRequest, SaveFileManifest, SaveRootManifest, SaveRootSource, capture_save_set,
    copy_manifest_files, manifest_differences, manifest_for_root, manifest_for_roots, materialize_revision,
    read_save_set_index, replace_root_from_sources,
};
use super::{
    AppError, Path, PathBuf, SaveSession, fs, log_warn, manifests_for_session_roots, pre_root_directory, session_directory,
};

/// Which of two saves keeps its place when one was written after the session
/// had read the folder for the last time.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum LaterSaves
{
    /// The session broke off and the player went on without the manager: what
    /// was written since stays.
    Stay,
    /// The session ended as it should, and something (a cloud client) wrote
    /// once more: the saves from before it come back.
    Yield,
}

/// What putting the saves back did.
pub(super) struct SavesPutBack
{
    pub(super) restored: usize,
    /// Saves written after the session had read the folder for the last time.
    pub(super) later: Vec<String>,
    /// What else there is to say about them, one sentence each.
    pub(super) remarks: Vec<String>,
}

impl SavesPutBack
{
    pub(super) fn note(&self) -> String
    {
        let mut note = format!("restored the pre-session live saves ({} file(s))", self.restored);
        for remark in &self.remarks
        {
            note.push_str("; ");
            note.push_str(remark);
        }
        return note;
    }
}

/// Give the save folders the saves they had before the session. A swap or a
/// restore cut short leaves only whole files: those from before and those of the
/// session's revisions. Any other file was written since. The session's set
/// keeps it too, because it may have been played on that set's saves; and what
/// cannot keep its place in the folder is copied beside the session's snapshot.
pub(super) fn put_saves_back(
    game_root: &Path,
    session: &SaveSession,
    rule: LaterSaves,
) -> Result<SavesPutBack, AppError>
{
    let mut done = SavesPutBack { restored: 0, later: Vec::new(), remarks: Vec::new() };
    let befores = manifests_for_session_roots(session);
    let swapped_in = swapped_in_files(game_root, session);
    // When nothing says which files the session brought, none of them stays.
    let rule = if swapped_in.is_some() { rule } else { LaterSaves::Yield };
    let mut laters = later_saves(game_root, session, &befores, &swapped_in.unwrap_or_default())?;
    done.later = laters.iter().flatten().map(|file| return file.path.clone()).collect();
    if !done.later.is_empty()
    {
        done.remarks.push(keep_with_set(game_root, session, &laters)?);
        if rule == LaterSaves::Yield
        {
            laters.iter_mut().for_each(Vec::clear);
        }
    }
    for (index, (root, before)) in session.roots.iter().zip(&befores).enumerate()
    {
        let folder = Path::new(&root.path);
        let snapshot = pre_root_directory(game_root, &session.session_id, index);
        let later = laters.get(index).map_or(&[][..], Vec::as_slice);
        let later_paths: BTreeSet<&str> = later.iter().map(|file| return file.path.as_str()).collect();
        let (replaced, mut files): (Vec<SaveFileManifest>, Vec<SaveFileManifest>) =
            before.files.iter().cloned().partition(|file| return later_paths.contains(file.path.as_str()));
        if let Some(aside) = copy_aside(game_root, session, index, &snapshot, &replaced)?
        {
            done.remarks.push(format!("the saves these replaced are in {}", aside.display()));
        }
        files.extend(later.iter().cloned());
        let merged = SaveRootManifest {
            label: before.label.clone(),
            total_bytes: files.iter().map(|file| return file.bytes).sum(),
            files,
        };
        let restored = replace_root_from_sources(game_root, folder, &merged, |file| {
            let source = if later_paths.contains(file.path.as_str()) { folder } else { &snapshot };
            return source.join(&file.path);
        })?;
        done.restored = done.restored.saturating_add(restored.saturating_sub(later_paths.len()));
    }
    return Ok(done);
}

/// Per folder, the files that are neither from before the session nor among
/// those it brought.
fn later_saves(
    game_root: &Path,
    session: &SaveSession,
    befores: &[SaveRootManifest],
    swapped_in: &BTreeSet<String>,
) -> Result<Vec<Vec<SaveFileManifest>>, AppError>
{
    let mut found = Vec::new();
    for (root, before) in session.roots.iter().zip(befores)
    {
        let had: BTreeSet<&str> = before.files.iter().map(|file| return file.sha256.as_str()).collect();
        let mut files = manifest_for_root(game_root, Path::new(&root.path), &root.label)?.files;
        files.retain(|file| {
            return !had.contains(file.sha256.as_str()) && !swapped_in.contains(&file.sha256);
        });
        found.push(files);
    }
    return Ok(found);
}

/// Keep these files as a revision of the session's set, over the saves the
/// session had, or beside its snapshot when the set cannot take them. The set
/// goes on from the revision it had. Returns where they are.
fn keep_with_set(
    game_root: &Path,
    session: &SaveSession,
    laters: &[Vec<SaveFileManifest>],
) -> Result<String, AppError>
{
    let names = laters.iter().flatten().map(|file| return file.path.as_str()).collect::<Vec<_>>().join(", ");
    return match capture_over_revision(game_root, session, laters)
    {
        Ok(revision) => Ok(format!(
            "written after the session: {names}; also kept as revision {revision} of save set `{}`",
            session.save_set
        )),
        Err(err) =>
        {
            let mut places = Vec::new();
            for (index, (root, files)) in session.roots.iter().zip(laters).enumerate()
            {
                let aside = copy_aside(game_root, session, index, Path::new(&root.path), files)?;
                places.extend(aside.map(|aside| return aside.display().to_string()));
            }
            Ok(format!(
                "written after the session: {names}; copied to {}, because save set `{}` could not keep them ({err})",
                places.join(", "),
                session.save_set
            ))
        }
    };
}

fn capture_over_revision(
    game_root: &Path,
    session: &SaveSession,
    laters: &[Vec<SaveFileManifest>],
) -> Result<String, AppError>
{
    let base = session.revisions.result.as_deref().unwrap_or(&session.revision);
    let staging = session_directory(game_root, &session.session_id).join("later");
    let folders: Vec<PathBuf> =
        (0..session.roots.len()).map(|index| return staging.join(index.to_string())).collect();
    let roots: Vec<SaveRootSource<'_>> = session
        .roots
        .iter()
        .zip(&folders)
        .map(|(root, folder)| return SaveRootSource { label: &root.label, path: folder })
        .collect();
    let stage = || -> Result<String, AppError> {
        for folder in &folders
        {
            fs::create_dir_all(folder)?;
        }
        materialize_revision(game_root, &session.save_set, base, &roots)?;
        for ((root, files), folder) in session.roots.iter().zip(laters).zip(&folders)
        {
            copy_manifest_files(Path::new(&root.path), &manifest_of("later", files), folder)?;
        }
        // A recovery that was itself cut short has kept them already.
        let staged = manifest_for_roots(game_root, &roots)?;
        let index = read_save_set_index(game_root, &session.save_set)?;
        if let Some(kept) =
            index.revisions.iter().find(|kept| return manifest_differences(&kept.roots, &staged).is_empty())
        {
            return Ok(kept.id.clone());
        }
        let captured = capture_save_set(CaptureRequest {
            game_root,
            name: &session.save_set,
            roots: &roots,
            reason: "written after the session, which the set does not go on from",
            source: "recovered",
            make_active: false,
            options: CaptureOptions { parent_override: Some(base), revision_id: None },
        })?;
        return Ok(captured.id);
    };
    let staged = stage();
    // A leftover copy is no reason to call the capture failed.
    if staging.is_dir()
        && let Err(err) = fs::remove_dir_all(&staging)
    {
        log_warn!("could not remove {}: {err}", staging.display());
    }
    return staged;
}

fn manifest_of(label: &str, files: &[SaveFileManifest]) -> SaveRootManifest
{
    return SaveRootManifest {
        label: label.to_string(),
        files: files.to_vec(),
        total_bytes: files.iter().map(|file| return file.bytes).sum(),
    };
}

/// The content of the revisions the session put into the folders or captured
/// from them; `None` when the set no longer says.
fn swapped_in_files(game_root: &Path, session: &SaveSession) -> Option<BTreeSet<String>>
{
    if !super::super::save_sets::is_save_set_present(game_root, &session.save_set)
    {
        return None;
    }
    // A damaged index does not say either.
    let Ok(index) = read_save_set_index(game_root, &session.save_set) else {
        return None;
    };
    let ids = [Some(session.revision.as_str()), session.revisions.result.as_deref()];
    return Some(
        index
            .revisions
            .iter()
            .filter(|revision| return ids.contains(&Some(revision.id.as_str())))
            .flat_map(|revision| return revision.roots.iter())
            .flat_map(|root| return root.files.iter())
            .map(|file| return file.sha256.clone())
            .collect(),
    );
}

/// Copy files of `from` beside the session's snapshot. Returns where, or
/// `None` when there are none.
fn copy_aside(
    game_root: &Path,
    session: &SaveSession,
    index: usize,
    from: &Path,
    files: &[SaveFileManifest],
) -> Result<Option<PathBuf>, AppError>
{
    if files.is_empty()
    {
        return Ok(None);
    }
    let aside = session_directory(game_root, &session.session_id).join("left").join(index.to_string());
    copy_manifest_files(from, &manifest_of("left", files), &aside)?;
    return Ok(Some(aside));
}
