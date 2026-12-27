//! The saves a profile's save set holds, revision by revision: the ones its next
//! session begins from, and what was kept before them.

use crate::capabilities::SaveMatcher;
use crate::prelude::{AppError, BTreeMap, BTreeSet, Path, PathBuf};
use crate::workspace::save_sets::{
    DatedSave, ListedSetSave, SaveRecency, SaveSetRevision, profile_save_set, read_save_set_index,
    saves_of_revision,
};
use super::{SavePolicyOverrides, resolve_save_policy};

/// What a revision says of its origin when an edit in the manager made it.
const EDITED_REVISION: &str = "edited";

/// One revision with saves in it.
#[derive(Clone, Debug)]
pub struct SetRevisionSaves
{
    pub id: String,
    pub captured_unix: u64,
    /// The user's own name for it, or why it was made.
    pub reason: String,
    /// The set goes on from this one.
    pub is_active: bool,
    /// The save written last comes first.
    pub saves: Vec<ListedSetSave>,
}

/// The saves of a profile's save set, the newest revision first.
#[derive(Clone, Debug)]
pub struct SetHistory
{
    pub set: String,
    pub revisions: Vec<SetRevisionSaves>,
    /// The contents that an edit in the manager made, and no game wrote.
    pub(super) edited: BTreeSet<PathBuf>,
}

impl SetHistory
{
    /// What the set's next session begins from.
    pub fn active(&self) -> Option<&SetRevisionSaves>
    {
        return self.revisions.iter().find(|revision| return revision.is_active);
    }

    /// The other revisions, the newest first.
    pub fn others(&self) -> impl Iterator<Item = &SetRevisionSaves>
    {
        return self.revisions.iter().filter(|revision| return !revision.is_active);
    }
}

/// The history of the save set that `profile` plays; `None` when it plays the
/// saves of the game's folder. A session in which nothing was saved leaves a
/// revision with the saves of the one before; only the newest of those is
/// listed, or the active one.
pub fn profile_set_history(game_root: &Path, profile: &str) -> Result<Option<SetHistory>, AppError>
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
