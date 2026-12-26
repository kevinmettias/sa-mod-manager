//! Saves that changed outside a session: whether they are progress, and keeping them with the set that holds the folder.

use std::collections::BTreeMap;

use crate::capabilities::SaveMatcher;
use crate::prelude::SaveSpec;
use super::super::save_sets::{
    CaptureOptions, CaptureRequest, FolderHolder, HoldingSet, SaveRootManifest, SaveRootSource, SaveSetRevision,
    capture_save_set, is_unowned_save_path, manifest_for_roots,
};
use super::{AppError, Path, active_session, log_info};

/// Which files of a save folder are saves, by the package of the game.
pub(super) struct SaveFiles<'a>
{
    game_root: &'a Path,
    /// Without save rules every owned file counts as a save.
    rules: Option<SaveSpec>,
}

impl<'a> SaveFiles<'a>
{
    pub(super) fn of(game_root: &'a Path, adapter: Option<&str>) -> Self
    {
        let rules = crate::game::GameContext::resolve(game_root)
            .save_spec()
            .or_else(|| return recorded_save_spec(adapter));
        return Self { game_root, rules };
    }

    /// The saves of one folder and their content. A save strategy that cannot
    /// answer is an error: guessing would adopt or ignore progress.
    fn list<'m>(&self, folder: &'m SaveRootManifest) -> Result<BTreeMap<&'m str, &'m str>, AppError>
    {
        let matcher = self.rules.as_ref().map(SaveMatcher::resolve).transpose()?;
        let mut found = BTreeMap::new();
        for file in folder.files.iter().filter(|file| return !is_unowned_save_path(&file.path))
        {
            let name = file.path.rsplit('/').next().unwrap_or(&file.path);
            let is_save = match &matcher
            {
                Some(matcher) => matcher.matches_file_name(self.game_root, name)?,
                None => true,
            };
            if is_save
            {
                found.insert(file.path.as_str(), file.sha256.as_str());
            }
        }
        return Ok(found);
    }

    /// Whether a folder that had saves has none any more. Then it was emptied
    /// or cannot be reached, and a set must not continue from that.
    pub(super) fn is_folder_lost(
        &self,
        before: &[SaveRootManifest],
        now: &[SaveRootManifest],
    ) -> Result<bool, AppError>
    {
        for (before, now) in before.iter().zip(now)
        {
            if !self.list(before)?.is_empty() && self.list(now)?.is_empty()
            {
                return Ok(true);
            }
        }
        return Ok(false);
    }

    /// Whether a save changed, not only a settings file, so that the set
    /// continues from `now`. Not when one of the folders lost its saves.
    pub(super) fn is_progress(
        &self,
        before: &[SaveRootManifest],
        now: &[SaveRootManifest],
    ) -> Result<bool, AppError>
    {
        for (one_before, one_now) in before.iter().zip(now)
        {
            if self.list(one_before)? != self.list(one_now)?
            {
                return Ok(!self.is_folder_lost(before, now)?);
            }
        }
        return Ok(false);
    }
}

/// The save rules of the adapter a session names, for a game folder whose own
/// package does not load.
fn recorded_save_spec(adapter: Option<&str>) -> Option<SaveSpec>
{
    let key = adapter?.trim();
    if key.is_empty()
    {
        return None;
    }
    let packages = crate::capabilities::package_store::platform_packages()?;
    for record in packages.records()
    {
        let crate::capabilities::PackageOutcome::Loaded(package) = &record.outcome else
        {
            continue;
        };
        if package.game.as_str().eq_ignore_ascii_case(key)
        {
            return packages.resolved(&record.id)?.saves;
        }
    }
    return None;
}

/// Whether the folders hold progress `save_set` does not have yet: its next
/// launch keeps it and continues from there. Not while a session is open: the
/// folders are that session's then.
pub(crate) fn has_outside_progress(
    game_root: &Path,
    save_set: &str,
    roots: &[SaveRootSource<'_>],
    adapter: Option<&str>,
) -> Result<bool, AppError>
{
    if active_session(game_root).is_some()
    {
        return Ok(false);
    }
    let actual = manifest_for_roots(game_root, roots)?;
    let holder = FolderHolder::find(game_root, save_set, roots, &actual);
    if !holder.set.as_ref().is_some_and(|set| return set.is(game_root, save_set))
    {
        return Ok(false);
    }
    return SaveFiles::of(game_root, adapter).is_progress(&holder.live, &actual);
}

/// Saves that changed in the folders since their holder's last session.
pub(super) struct OutsideChanges<'a>
{
    /// The install that found them.
    pub(super) game_root: &'a Path,
    /// The set that holds the folders, whose saves they are.
    pub(super) set: &'a HoldingSet,
    pub(super) roots: &'a [SaveRootSource<'a>],
    pub(super) reason: &'a str,
    /// The set continues from here.
    pub(super) is_progress: bool,
}

/// Keep changes made outside a session as a revision of the set that holds the
/// folders, and record that they now hold what that set has.
pub(super) fn keep_outside_changes(changes: OutsideChanges<'_>) -> Result<SaveSetRevision, AppError>
{
    let captured = capture_save_set(CaptureRequest {
        game_root: &changes.set.game_root,
        name: &changes.set.name,
        roots: changes.roots,
        reason: changes.reason,
        source: "external",
        make_active: changes.is_progress,
        options: CaptureOptions::default(),
    })?;
    // What was captured, not what is there now: a save written in between is
    // a change of its own.
    FolderHolder::record(changes.game_root, changes.roots, Some(changes.set), Some(&captured.id), &captured.roots)?;
    return Ok(captured);
}

/// Keep what was played without the manager in the folders `save_set` holds,
/// before the set is told to go on from another revision. The next session
/// would otherwise find it and go on from there instead.
pub(crate) fn keep_play_before_moving(game_root: &Path, save_set: &str) -> Result<(), AppError>
{
    if active_session(game_root).is_some()
    {
        return Ok(());
    }
    for folders in FolderHolder::folders_of(game_root, save_set)
    {
        let roots: Vec<SaveRootSource<'_>> = folders
            .iter()
            .map(|(label, path)| return SaveRootSource { label, path })
            .collect();
        let actual = manifest_for_roots(game_root, &roots)?;
        let holder = FolderHolder::find(game_root, save_set, &roots, &actual);
        let Some(set) = holder.set.as_ref().filter(|set| return set.is(game_root, save_set)) else {
            continue;
        };
        if holder.changes(&actual).is_empty()
        {
            continue;
        }
        let kept = keep_outside_changes(OutsideChanges {
            game_root,
            set,
            roots: &roots,
            reason: "played without the manager, before the set went on from another revision",
            is_progress: SaveFiles::of(game_root, None).is_progress(&holder.live, &actual)?,
        })?;
        log_info!("saves changed without the manager are kept as revision {} of `{save_set}`", kept.id);
    }
    return Ok(());
}
