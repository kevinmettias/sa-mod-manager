//! The saves a profile's save set holds, revision by revision: the ones its next
//! session begins from, and what was kept before them.

use crate::capabilities::SaveMatcher;
use crate::prelude::{AppError, BTreeMap, Path};
use crate::workspace::save_sets::{
    DatedSave, ListedSetSave, SaveRecency, SaveSetRevision, SetSave, profile_save_set, read_save_set_index,
    saves_of_revision,
};
use super::{SavePolicyOverrides, resolve_save_policy};

/// One revision with saves in it.
#[derive(Clone, Debug)]
pub(crate) struct SetRevisionSaves
{
    pub(crate) id: String,
    pub(crate) captured_unix: u64,
    /// The user's own name for it, or why it was made.
    pub(crate) reason: String,
    /// The set goes on from this one.
    pub(crate) is_active: bool,
    /// The save written last comes first.
    pub(crate) saves: Vec<ListedSetSave>,
}

/// The saves of a profile's save set, the newest revision first.
#[derive(Clone, Debug)]
pub(crate) struct SetHistory
{
    pub(crate) set: String,
    pub(crate) revisions: Vec<SetRevisionSaves>,
}

impl SetHistory
{
    /// What the set's next session begins from.
    pub(crate) fn active(&self) -> Option<&SetRevisionSaves>
    {
        return self.revisions.iter().find(|revision| return revision.is_active);
    }

    /// The save the player had before `shown`, by its date and then by the
    /// game's own order. A session in which nothing was saved leaves the same
    /// one again, which is passed over.
    pub(crate) fn before(&self, shown: &SetSave) -> Option<&ListedSetSave>
    {
        let saves: Vec<&ListedSetSave> =
            self.revisions.iter().flat_map(|revision| return revision.saves.iter()).collect();
        let at = saves.iter().position(|save| return save.save == *shown)?;
        let current = saves.get(at)?;
        let earlier: Vec<&ListedSetSave> = saves
            .iter()
            .skip(at)
            .filter(|save| return save.content != current.content && save.written_unix <= current.written_unix)
            .copied()
            .collect();
        let dated: Vec<DatedSave> = earlier.iter().map(|save| return dated(save)).collect();
        let newest = SaveRecency::for_game(&shown.game_root).newest(&dated)?;
        return earlier.into_iter().find(|save| return save.content == newest.content);
    }

    /// The other revisions, the newest first.
    pub(crate) fn others(&self) -> impl Iterator<Item = &SetRevisionSaves>
    {
        return self.revisions.iter().filter(|revision| return !revision.is_active);
    }
}

/// The history of the save set that `profile` plays; `None` when it plays the
/// saves of the game's folder. A session in which nothing was saved leaves a
/// revision with the saves of the one before; only the newest of those is
/// listed, or the active one.
pub(crate) fn profile_set_history(game_root: &Path, profile: &str) -> Result<Option<SetHistory>, AppError>
{
    let Some(set) = crate::workspace::load_profile_for_edit(game_root, profile)
        .ok()
        .and_then(|profile| return profile_save_set(&profile))
    else
    {
        return Ok(None);
    };
    let policy = resolve_save_policy(game_root, profile, &SavePolicyOverrides::default());
    let Some(spec) = &policy.package_saves else
    {
        return Ok(None);
    };
    let matcher = SaveMatcher::resolve(spec)?;
    let recency = SaveRecency::for_game(game_root);
    let index = read_save_set_index(game_root, &set)?;
    let first_captures = first_captures(&index.revisions);
    let mut revisions: Vec<SetRevisionSaves> = Vec::new();
    for revision in index.revisions.iter().rev()
    {
        let mut saves =
            saves_of_revision(game_root, &set, revision, |name| return matcher.matches_file_name(game_root, name))?;
        if saves.is_empty()
        {
            continue;
        }
        for save in saves.iter_mut().filter(|save| return save.written_unix == 0)
        {
            save.written_unix = save.sha256_in(revision).and_then(|sha256| return first_captures.get(sha256)).copied().unwrap_or(0);
        }
        let is_active = index.active.as_deref() == Some(revision.id.as_str());
        if let Some(newer) = revisions.last_mut().filter(|newer| return has_same_saves(&newer.saves, &saves))
        {
            if is_active && !newer.is_active
            {
                newer.id.clone_from(&revision.id);
                newer.captured_unix = revision.captured_unix;
                newer.is_active = true;
                newer.saves = in_order(saves, &recency);
            }
            continue;
        }
        saves = in_order(saves, &recency);
        revisions.push(SetRevisionSaves {
            id: revision.id.clone(),
            captured_unix: revision.captured_unix,
            reason: revision.label.clone().unwrap_or_else(|| return revision.reason.clone()),
            is_active,
            saves,
        });
    }
    return Ok(Some(SetHistory { set, revisions }));
}

/// When each captured content was first stored. It dates the saves of revisions
/// that recorded no file times.
fn first_captures(revisions: &[SaveSetRevision]) -> BTreeMap<&str, u64>
{
    let mut first = BTreeMap::new();
    for revision in revisions
    {
        for file in revision.roots.iter().flat_map(|root| return root.files.iter())
        {
            let captured = first.entry(file.sha256.as_str()).or_insert(revision.captured_unix);
            *captured = revision.captured_unix.min(*captured);
        }
    }
    return first;
}

fn dated(save: &ListedSetSave) -> DatedSave
{
    return DatedSave {
        path: save.save.file.clone(),
        written_unix: save.written_unix,
        content: save.content.clone(),
    };
}

fn has_same_saves(left: &[ListedSetSave], right: &[ListedSetSave]) -> bool
{
    let contents = |saves: &[ListedSetSave]| {
        let mut contents: Vec<_> = saves.iter().map(|save| return (save.save.file.clone(), save.content.clone())).collect();
        contents.sort();
        return contents;
    };
    return contents(left) == contents(right);
}

/// The save the game wrote last first, the others by their time.
fn in_order(mut saves: Vec<ListedSetSave>, recency: &SaveRecency) -> Vec<ListedSetSave>
{
    saves.sort_by(|left, right| return right.written_unix.cmp(&left.written_unix));
    let dated: Vec<DatedSave> = saves.iter().map(dated).collect();
    let newest = recency.newest(&dated).map(|save| return save.path.clone());
    if let Some(at) = newest.and_then(|path| return saves.iter().position(|save| return save.save.file == path))
    {
        let first = saves.remove(at);
        saves.insert(0, first);
    }
    return saves;
}
