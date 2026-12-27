//! The saves a profile's save set holds, revision by revision: the ones its next
//! session begins from, and what was kept before them.

use crate::capabilities::SaveMatcher;
use crate::prelude::{AppError, BTreeMap, BTreeSet, Path, PathBuf};
use crate::workspace::save_sets::{
    DatedSave, ListedSetSave, SaveRecency, SaveSetRevision, SetSave, profile_save_set, read_save_set_index,
    saves_of_revision,
};
use super::{SavePolicyOverrides, resolve_save_policy};

/// What a revision says of its origin when an edit in the manager made it.
const EDITED_REVISION: &str = "edited";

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
    /// The contents that an edit in the manager made, and no game wrote.
    pub(super) edited: BTreeSet<PathBuf>,
}

/// One save of a set's history, wherever it was kept first.
#[derive(Clone, Debug)]
pub(crate) struct KeptSave
{
    pub(crate) listed: ListedSetSave,
    /// An edit in the manager made it, and not the game.
    pub(crate) is_edited: bool,
}

impl SetHistory
{
    /// What the set's next session begins from.
    pub(crate) fn active(&self) -> Option<&SetRevisionSaves>
    {
        return self.revisions.iter().find(|revision| return revision.is_active);
    }

    /// Whether the player had `save` after `other`.
    pub(crate) fn comes_after(&self, game_root: &Path, save: &SetSave, other: &SetSave) -> bool
    {
        let timeline = self.timeline(game_root);
        let place = |save: &SetSave| {
            let content = self.content_of(save)?;
            return timeline.iter().position(|kept| return kept.listed.content == content);
        };
        return place(save).zip(place(other)).is_some_and(|(save, other)| return save > other);
    }

    /// The file with the content of one save of the set.
    pub(crate) fn content_of(&self, save: &SetSave) -> Option<&Path>
    {
        let mut saves = self.revisions.iter().flat_map(|revision| return revision.saves.iter());
        return saves.find(|listed| return listed.save == *save).map(|listed| return listed.content.as_path());
    }

    /// Every save of the set once, the oldest first. A save that several
    /// revisions hold, or several files, is told by the oldest of them: what the
    /// game keeps beside it is then as it was at the time.
    pub(crate) fn timeline(&self, game_root: &Path) -> Vec<KeptSave>
    {
        let mut kept: Vec<&ListedSetSave> = Vec::new();
        let mut seen = BTreeSet::new();
        for save in self.revisions.iter().rev().flat_map(|revision| return revision.saves.iter())
        {
            if seen.insert(&save.content)
            {
                kept.push(save);
            }
        }
        kept.sort_by_key(|save| return save.written_unix);
        order_equal_times(&mut kept, &SaveRecency::for_game(game_root));
        return kept
            .into_iter()
            .map(|save| return KeptSave { listed: save.clone(), is_edited: self.edited.contains(&save.content) })
            .collect();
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
    let mut edited = BTreeSet::new();
    let mut revisions: Vec<SetRevisionSaves> = Vec::new();
    for revision in index.revisions.iter().rev()
    {
        let mut saves =
            saves_of_revision(game_root, &set, revision, |name| return matcher.matches_file_name(game_root, name))?;
        if saves.is_empty()
        {
            continue;
        }
        for save in &mut saves
        {
            let first = save.sha256_in(revision).and_then(|sha256| return first_captures.get(sha256));
            if save.written_unix == 0
            {
                save.written_unix = first.map_or(0, |first| return first.captured_unix);
            }
            if first.is_some_and(|first| return first.is_edited)
            {
                edited.insert(save.content.clone());
            }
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
    return Ok(Some(SetHistory { set, revisions, edited }));
}

/// How one content came into the set.
struct FirstCapture
{
    captured_unix: u64,
    /// The revision was made by an edit in the manager.
    is_edited: bool,
}

/// When each captured content was first stored. It dates the saves of revisions
/// that recorded no file times.
fn first_captures(revisions: &[SaveSetRevision]) -> BTreeMap<&str, FirstCapture>
{
    let mut first: BTreeMap<&str, FirstCapture> = BTreeMap::new();
    for revision in revisions
    {
        for file in revision.roots.iter().flat_map(|root| return root.files.iter())
        {
            let captured = first.entry(file.sha256.as_str()).or_insert_with(|| {
                return FirstCapture {
                    captured_unix: revision.captured_unix,
                    is_edited: revision.source == EDITED_REVISION,
                };
            });
            captured.captured_unix = revision.captured_unix.min(captured.captured_unix);
        }
    }
    return first;
}

/// Put saves of the same second in the game's own order, the oldest first. The
/// others stay in the order of their times.
fn order_equal_times(saves: &mut [&ListedSetSave], recency: &SaveRecency)
{
    for tied in saves.chunk_by_mut(|left, right| return left.written_unix == right.written_unix)
    {
        let mut left = tied.len();
        while left > 1
        {
            let open: Vec<DatedSave> = tied.iter().take(left).map(|save| return dated(save)).collect();
            let newest = recency.newest(&open).and_then(|newest| {
                return open.iter().position(|save| return save.content == newest.content);
            });
            left = left.saturating_sub(1);
            tied.swap(newest.unwrap_or(left), left);
        }
    }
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
