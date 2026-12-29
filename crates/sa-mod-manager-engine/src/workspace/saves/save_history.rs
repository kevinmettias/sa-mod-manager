//! Every save a player had, the oldest first. A profile with a save set has them
//! in the set. Without one they are in the game's save folder, which has the
//! last of each, in the backups of that folder from before each launch, and in the
//! copies the save editor keeps of what it changes.

use crate::capabilities::SaveMatcher;
use crate::prelude::{AppError, BTreeMap, BTreeSet, Path, PathBuf, log_warn, sha256_file};
use crate::workspace::save_editing::taking_back::is_taking_back;
use crate::workspace::save_sets::{DatedSave, SaveRecency, are_written_together, file_mtime_nanos};
use crate::workspace::save_write::edit_log::{KeptEdit, edits_in};
use crate::workspace::saves_reconstruction::{restore_history, snapshots_of_folder};
use super::save_place::SavePlace;
use super::set_history::{SetHistory, profile_set_history};
use super::{ResolvedSavePolicy, SavePolicyOverrides, resolve_save_policy, scan_saves_for_rules};

const NANOS_PER_SECOND: u64 = 1_000_000_000;

/// One save the player had, at the oldest place that has it: what the game
/// keeps beside it is there as it was at the time.
#[derive(Clone, Debug)]
pub struct KeptSave
{
    pub place: SavePlace,
    /// Seconds since the Unix epoch; zero when nothing recorded it.
    pub written_unix: u64,
    /// The file that has its content, the same for every place with that content.
    pub content: PathBuf,
    /// What tells that content from any other. The file can get another one: the
    /// game writes over its saves.
    pub identity: String,
    /// An edit in the manager made it, and not the game.
    pub is_edited: bool,
    /// That edit was taken back, so the player did not go on from it.
    pub is_taken_back: bool,
}

/// The player put older saves back and went on from those: what was saved
/// between the two times leads to nothing that came later.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WentBack
{
    pub(super) to_unix: u64,
    pub(super) at_unix: u64,
}

/// Whether the player had gone back to before `earlier` when they went on to
/// `later`. `went_back` is in the order it happened: going back can itself be
/// undone, by putting the saves from before it back.
pub(super) fn is_left_behind(went_back: &[WentBack], earlier: &KeptSave, later: &KeptSave) -> bool
{
    let mut seen_from = later.written_unix;
    for WentBack { to_unix, at_unix } in went_back.iter().rev()
    {
        if *at_unix >= seen_from
        {
            continue;
        }
        if earlier.written_unix > *to_unix
        {
            return earlier.written_unix <= *at_unix;
        }
        seen_from = *to_unix;
    }
    return false;
}

/// Where the saves of a history come from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HistorySource
{
    Set(String),
    /// The save folder and so many backups of it or of a save in it.
    Folder { backups: usize },
}

impl HistorySource
{
    pub fn in_words(&self) -> String
    {
        return match self
        {
            Self::Set(set) => format!("save set `{set}`"),
            Self::Folder { backups: 0 } => "the save folder, which has no backup yet".to_string(),
            Self::Folder { backups: 1 } => "the save folder and its backup".to_string(),
            Self::Folder { backups } => format!("the save folder and its {backups} backups"),
        };
    }
}

#[derive(Clone, Debug)]
pub struct SaveHistory
{
    pub source: HistorySource,
    saves: Vec<KeptSave>,
    /// Which content each place has, those told by an older place too.
    contents: Vec<(SavePlace, PathBuf)>,
    went_back: Vec<WentBack>,
}

impl SaveHistory
{
    /// The saves of a save set, and those of a session with it that did not end yet.
    pub fn of_set(history: &SetHistory, game_root: &Path) -> Self
    {
        let listed = history.revisions.iter().rev().flat_map(|revision| return revision.saves.iter());
        let found = listed.map(|save| {
            return KeptSave {
                place: SavePlace::InSet(save.save.clone()),
                written_unix: save.written_unix,
                content: save.content.clone(),
                identity: save.content.to_string_lossy().into_owned(),
                is_edited: history.edited.contains(&save.content),
                is_taken_back: history.taken_back.contains(&save.content),
            };
        });
        let in_play = history.in_play.iter().map(|save| {
            return KeptSave {
                place: SavePlace::File(save.path.clone()),
                written_unix: save.written_unix,
                content: save.path.clone(),
                identity: save.sha256.clone(),
                is_edited: save.is_edited,
                is_taken_back: false,
            };
        });
        let source = HistorySource::Set(history.set.clone());
        return Self { went_back: history.went_back.clone(), ..Self::new(source, found.chain(in_play).collect(), game_root) };
    }

    /// The saves in the folder the game writes to and in the backups of it;
    /// `None` when there is none.
    pub(super) fn of_folder(game_root: &Path, policy: &ResolvedSavePolicy) -> Result<Option<Self>, AppError>
    {
        let (Some(folder), Some(spec)) = (policy.save_root.folder()?, &policy.package_saves) else
        {
            return Ok(None);
        };
        let matcher = SaveMatcher::resolve(spec)?;
        let backups = snapshots_of_folder(&policy.backup_dir, Some(folder));
        let edits = edits_in(folder);
        let edited = made_by_edits(&edits);
        let mut first_with: BTreeMap<String, PathBuf> = BTreeMap::new();
        let mut found = Vec::new();
        let mut keep = |path: PathBuf, sha256: String, written_unix: u64| {
            let is_edited = edited.contains(sha256.as_str());
            let content = first_with.entry(sha256.clone()).or_insert_with(|| return path.clone()).clone();
            let place = SavePlace::File(path);
            found.push(KeptSave { place, written_unix, content, identity: sha256, is_edited, is_taken_back: false });
        };
        for (directory, backup) in backups.iter().rev()
        {
            for file in &backup.files
            {
                let name = file.name.rsplit(['/', '\\']).next().unwrap_or(&file.name);
                if matcher.matches_file_name(game_root, name)?
                {
                    keep(directory.join(&file.name), file.sha256.clone(), file.mtime_unix);
                }
            }
        }
        let mut copies = 0usize;
        for (record, before) in edits.iter().filter_map(|edit| return Some((&edit.record, edit.before.as_ref()?)))
        {
            copies = copies.saturating_add(1);
            if matcher.matches_file_name(game_root, &record.name_before)?
            {
                let written_unix = file_mtime_nanos(before).map_or(record.edited_unix, |nanos| return nanos / NANOS_PER_SECOND);
                keep(before.clone(), record.before_sha256.clone(), written_unix);
            }
        }
        let mut taken_back = taken_back(&edits);
        for file in scan_saves_for_rules(folder, policy.save_rules().as_ref())?
        {
            let path = PathBuf::from(file.path);
            match sha256_file(&path)
            {
                Ok(sha256) =>
                {
                    taken_back.remove(sha256.as_str());
                    keep(path, sha256, file.mtime_unix);
                }
                // The game may be writing it right now.
                Err(error) => log_warn!("the save {} is left out of the history: {error}", path.display()),
            }
        }
        for save in &mut found
        {
            save.is_taken_back = taken_back.contains(save.identity.as_str());
        }
        let source = HistorySource::Folder { backups: backups.len().saturating_add(copies) };
        let created = |id: &str| return backups.iter().find(|(_, backup)| return backup.id == id).map(|(_, backup)| return backup.created_unix);
        let went_back = restore_history(game_root).into_iter().filter_map(|entry| {
            let to_unix = created(entry.get("snapshot")?.as_str()?)?;
            return Some(WentBack { to_unix, at_unix: entry.get("restored_unix")?.as_u64()? });
        });
        let went_back = went_back.collect();
        return Ok((!found.is_empty()).then(|| return Self { went_back, ..Self::new(source, found, game_root) }));
    }

    /// `found` has the older places first.
    fn new(source: HistorySource, found: Vec<KeptSave>, game_root: &Path) -> Self
    {
        let contents = found.iter().map(|save| return (save.place.clone(), save.content.clone())).collect();
        let mut seen = BTreeSet::new();
        let mut saves: Vec<KeptSave> = found.into_iter().filter(|save| return seen.insert(save.content.clone())).collect();
        saves.sort_by_key(|save| return save.written_unix);
        order_written_together(&mut saves, &SaveRecency::for_game(game_root));
        return Self { source, saves, contents, went_back: Vec::new() };
    }

    /// The times at which older saves were put back.
    pub(super) fn went_back(&self) -> &[WentBack]
    {
        return &self.went_back;
    }

    /// Every save once, the oldest first.
    pub fn saves(&self) -> &[KeptSave]
    {
        return &self.saves;
    }

    /// The file with the content of a save of this history.
    pub fn content_of(&self, place: &SavePlace) -> Option<&Path>
    {
        return self.contents.iter().find(|(known, _)| return known == place).map(|(_, content)| return content.as_path());
    }

    /// Whether the player had `save` after `other`.
    pub fn comes_after(&self, save: &SavePlace, other: &SavePlace) -> bool
    {
        let at = |place: &SavePlace| {
            let content = self.content_of(place)?;
            return self.saves.iter().position(|kept| return kept.content == content);
        };
        return at(save).zip(at(other)).is_some_and(|(save, other)| return save > other);
    }

    /// The save of this history that `place` holds.
    pub fn kept_at(&self, place: &SavePlace) -> Option<&KeptSave>
    {
        let content = self.content_of(place)?;
        return self.saves.iter().find(|kept| return kept.content == content);
    }
}

/// The saves that the player of `profile` had; `None` when there is none.
pub fn play_history(game_root: &Path, profile: &str) -> Result<Option<SaveHistory>, AppError>
{
    return play_history_with(profile_set_history(game_root, profile)?.as_ref(), game_root, profile);
}

/// The same for a caller that has read the save set of the profile.
pub fn play_history_with(set: Option<&SetHistory>, game_root: &Path, profile: &str) -> Result<Option<SaveHistory>, AppError>
{
    if let Some(set) = set
    {
        return Ok(Some(SaveHistory::of_set(set, game_root)));
    }
    return SaveHistory::of_folder(game_root, &resolve_save_policy(game_root, profile, &SavePolicyOverrides::default()));
}

/// The contents that an edit made: those that no earlier edit started from.
pub(super) fn made_by_edits(edits: &[KeptEdit]) -> BTreeSet<&str>
{
    let (mut known, mut edited) = (BTreeSet::new(), BTreeSet::new());
    for KeptEdit { record, .. } in edits
    {
        known.insert(record.before_sha256.as_str());
        if known.insert(record.after_sha256.as_str())
        {
            edited.insert(record.after_sha256.as_str());
        }
    }
    return edited;
}

/// The contents of edits that were taken back and not made again since.
fn taken_back(edits: &[KeptEdit]) -> BTreeSet<&str>
{
    let mut taken_back = BTreeSet::new();
    for KeptEdit { record, .. } in edits
    {
        if is_taking_back(&record.reason)
        {
            taken_back.insert(record.before_sha256.as_str());
        }
        else
        {
            taken_back.remove(record.after_sha256.as_str());
        }
    }
    return taken_back;
}

/// Put saves written together in the game's own order, the oldest first. The
/// others stay in the order of their times.
fn order_written_together(saves: &mut [KeptSave], recency: &SaveRecency)
{
    for tied in saves.chunk_by_mut(|left, right| return are_written_together(left.written_unix, right.written_unix))
    {
        let mut left = tied.len();
        while left > 1
        {
            let open: Vec<DatedSave> = tied.iter().take(left).map(dated).collect();
            let newest = recency.newest(&open).and_then(|newest| {
                return open.iter().position(|save| return save.content == newest.content);
            });
            left = left.saturating_sub(1);
            tied.swap(newest.unwrap_or(left), left);
        }
    }
}

fn dated(save: &KeptSave) -> DatedSave
{
    return DatedSave { path: save.place.slot(), written_unix: save.written_unix, content: save.content.clone() };
}
