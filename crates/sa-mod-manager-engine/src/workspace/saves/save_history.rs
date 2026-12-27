//! Every save a player had, the oldest first. A profile with a save set has them
//! in the set. Without one they are in the game's save folder, which has the
//! last of each, in the backups of that folder from before each launch, and in the
//! copies the save editor keeps of what it changes.

use crate::capabilities::SaveMatcher;
use crate::prelude::{AppError, BTreeMap, BTreeSet, Path, PathBuf, log_warn, sha256_file};
use crate::workspace::save_sets::{DatedSave, SaveRecency, file_mtime_nanos};
use crate::workspace::save_write::edit_log::{KeptEdit, edits_in};
use crate::workspace::saves_reconstruction::snapshots_of_folder;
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
    /// An edit in the manager made it, and not the game.
    pub is_edited: bool,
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
}

impl SaveHistory
{
    /// The saves of a save set.
    pub fn of_set(history: &SetHistory, game_root: &Path) -> Self
    {
        let listed = history.revisions.iter().rev().flat_map(|revision| return revision.saves.iter());
        let found = listed.map(|save| {
            return KeptSave {
                place: SavePlace::InSet(save.save.clone()),
                written_unix: save.written_unix,
                content: save.content.clone(),
                is_edited: history.edited.contains(&save.content),
            };
        });
        return Self::new(HistorySource::Set(history.set.clone()), found.collect(), game_root);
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
            let content = first_with.entry(sha256).or_insert_with(|| return path.clone()).clone();
            found.push(KeptSave { place: SavePlace::File(path), written_unix, content, is_edited });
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
        for edit in &edits
        {
            if matcher.matches_file_name(game_root, &edit.record.name_before)?
            {
                let written_unix = file_mtime_nanos(&edit.before).map_or(edit.record.edited_unix, |nanos| return nanos / NANOS_PER_SECOND);
                keep(edit.before.clone(), edit.record.before_sha256.clone(), written_unix);
            }
        }
        for file in scan_saves_for_rules(folder, policy.save_rules().as_ref())?
        {
            let path = PathBuf::from(file.path);
            match sha256_file(&path)
            {
                Ok(sha256) => keep(path, sha256, file.mtime_unix),
                // The game may be writing it right now.
                Err(error) => log_warn!("the save {} is left out of the history: {error}", path.display()),
            }
        }
        let source = HistorySource::Folder { backups: backups.len().saturating_add(edits.len()) };
        return Ok((!found.is_empty()).then(|| return Self::new(source, found, game_root)));
    }

    /// `found` has the older places first.
    fn new(source: HistorySource, found: Vec<KeptSave>, game_root: &Path) -> Self
    {
        let contents = found.iter().map(|save| return (save.place.clone(), save.content.clone())).collect();
        let mut seen = BTreeSet::new();
        let mut saves: Vec<KeptSave> = found.into_iter().filter(|save| return seen.insert(save.content.clone())).collect();
        saves.sort_by_key(|save| return save.written_unix);
        order_equal_times(&mut saves, &SaveRecency::for_game(game_root));
        return Self { source, saves, contents };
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
fn made_by_edits(edits: &[KeptEdit]) -> BTreeSet<&str>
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

/// Put saves of the same second in the game's own order, the oldest first. The
/// others stay in the order of their times.
fn order_equal_times(saves: &mut [KeptSave], recency: &SaveRecency)
{
    for tied in saves.chunk_by_mut(|left, right| return left.written_unix == right.written_unix)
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
