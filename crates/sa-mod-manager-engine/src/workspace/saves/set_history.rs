//! The saves a profile's save set holds, revision by revision: the ones its next
//! session begins from, and what was kept before them.

use crate::capabilities::SaveMatcher;
use crate::prelude::{AppError, BTreeMap, BTreeSet, Path, PathBuf, SaveRules, log_warn, sha256_file};
use crate::workspace::save_editing::taking_back::is_taking_back;
use crate::workspace::save_session::unended_session_of;
use crate::workspace::save_sets::{
    DatedSave, EDITED_REVISION, ListedSetSave, SaveRecency, SaveSetIndex, SaveSetRevision, profile_save_set,
    read_save_set_index, saves_of_revision,
};
use crate::workspace::save_write::edit_log::edits_in;
use super::save_history::{WentBack, made_by_edits};
use super::{SavePolicyOverrides, resolve_save_policy, scan_saves_for_rules};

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
    /// Those of them whose edit was taken back.
    pub(super) taken_back: BTreeSet<PathBuf>,
    pub(super) went_back: Vec<WentBack>,
    /// What was saved in a session that did not end yet. No revision has it before then.
    pub(super) in_play: Vec<SaveInPlay>,
}

/// A save in the folder of the game that its save set does not have yet.
#[derive(Clone, Debug)]
pub(super) struct SaveInPlay
{
    pub(super) path: PathBuf,
    pub(super) sha256: String,
    pub(super) written_unix: u64,
    pub(super) is_edited: bool,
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
    let contents_taken_back = contents_taken_back(&index);
    let (mut edited, mut taken_back) = (BTreeSet::new(), BTreeSet::new());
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
            if save.sha256_in(revision).is_some_and(|sha256| return contents_taken_back.contains(sha256))
            {
                taken_back.insert(save.content.clone());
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
    let went_back = went_back(&index.revisions);
    let in_play = saves_in_play(game_root, &index, policy.save_rules().as_ref())?;
    return Ok(Some(SetHistory { set, revisions, edited, taken_back, went_back, in_play }));
}

/// The saves of the session that did not end yet and that no revision has.
fn saves_in_play(game_root: &Path, index: &SaveSetIndex, rules: Option<&SaveRules>) -> Result<Vec<SaveInPlay>, AppError>
{
    let Some(session) = unended_session_of(game_root, &index.name) else
    {
        return Ok(Vec::new());
    };
    let kept: BTreeSet<&str> = index.revisions.iter().flat_map(contents_of).collect();
    let mut found = Vec::new();
    for folder in session.roots.iter().map(|root| return Path::new(&root.path)).filter(|folder| return folder.is_dir())
    {
        let edits = edits_in(folder);
        let edited = made_by_edits(&edits);
        for file in scan_saves_for_rules(folder, rules)?
        {
            let path = PathBuf::from(file.path);
            match sha256_file(&path)
            {
                Ok(sha256) if kept.contains(sha256.as_str()) =>
                {}
                Ok(sha256) => found.push(SaveInPlay { is_edited: edited.contains(sha256.as_str()), path, sha256, written_unix: file.mtime_unix }),
                // The game may be writing it right now.
                Err(error) => log_warn!("the save {} is left out of the history: {error}", path.display()),
            }
        }
    }
    return Ok(found);
}

/// The contents that edits made which were taken back. One the set goes on from
/// is not among them.
fn contents_taken_back(index: &SaveSetIndex) -> BTreeSet<&str>
{
    let mut taken_back = BTreeSet::new();
    for revision in index.revisions.iter().filter(|revision| return revision.source == EDITED_REVISION)
    {
        let Some(parent) = index.revisions.iter().find(|other| return Some(other.id.as_str()) == revision.parent.as_deref()) else
        {
            continue;
        };
        let (before, after) = (contents_of(parent), contents_of(revision));
        if is_taking_back(&revision.reason)
        {
            taken_back.extend(before.difference(&after).copied());
            continue;
        }
        for made in after.difference(&before)
        {
            taken_back.remove(made);
        }
    }
    let active = index.revisions.iter().find(|revision| return index.active.as_deref() == Some(revision.id.as_str()));
    for kept in active.map(contents_of).unwrap_or_default()
    {
        taken_back.remove(kept);
    }
    return taken_back;
}

fn contents_of(revision: &SaveSetRevision) -> BTreeSet<&str>
{
    return revision.roots.iter().flat_map(|root| return root.files.iter().map(|file| return file.sha256.as_str())).collect();
}

/// When the set went on from another revision than the newest one.
fn went_back(revisions: &[SaveSetRevision]) -> Vec<WentBack>
{
    let mut found = Vec::new();
    for (at, pair) in revisions.windows(2).enumerate()
    {
        let [newest, next] = pair else
        {
            continue;
        };
        let older = revisions.get(..at).unwrap_or_default();
        if let Some(from) = older.iter().find(|older| return Some(older.id.as_str()) == next.parent.as_deref())
        {
            found.push(WentBack { to_unix: from.captured_unix, at_unix: newest.captured_unix });
        }
    }
    return found;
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
