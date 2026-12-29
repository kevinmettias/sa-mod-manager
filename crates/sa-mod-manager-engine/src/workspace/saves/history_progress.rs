//! How far the player was in each save of a history: the game's percentage and
//! the checklist, save by save, with what was done between two of them.

use crate::capabilities::progress::{
    Campaign,
    ChangedItem, ChecklistKind, Evaluated, ManualMarks, MovedItem, NeededPart, ProgressLayout, ProgressReport, SaveChecklist,
    SaveToCheck, StoryStanding, can_lead_to, changed_items, done_on_the_way, load_checklist, moved_items,
};
use crate::prelude::{AppError, BTreeSet, Path};
use super::save_history::{HistorySource, KeptSave, SaveHistory, WentBack, is_left_behind};
use super::save_place::SavePlace;
use super::super::save_editing::route::cut_off_error;
use std::sync::Arc;

/// The checklist of one save, kept so that no save is read twice.
#[derive(Debug)]
pub struct SaveReading
{
    kind: ChecklistKind,
    progress: ProgressLayout,
    report: ProgressReport,
}

impl SaveReading
{
    /// Where the save stands in the story, when its package says.
    pub fn story(&self) -> Option<&StoryStanding>
    {
        return self.report.story.as_ref();
    }

    /// Whether both saves have the same checklist: they are of one game and, for
    /// a game with episodes, of one episode.
    pub fn has_checklist_of(&self, other: &Self) -> bool
    {
        return self.kind == other.kind;
    }

    /// Read a save with the file the game keeps beside it, as both were at
    /// the time.
    pub fn of(save: &SavePlace, codec_root: &Path) -> Result<Self, AppError>
    {
        return Self::of_known_kind(save, codec_root)?
            .ok_or_else(|| return AppError::Usage("no loaded game package can read it".to_string()));
    }

    /// The same, and nothing for a save whose kind no package reads. So an error is about
    /// this file: it was cut off, or it is damaged.
    pub fn of_known_kind(save: &SavePlace, codec_root: &Path) -> Result<Option<Self>, AppError>
    {
        let bytes = save.read()?;
        let path = save.path();
        let beside = |name: &str| return save.read_beside(name);
        let Some(checklist) = load_checklist(&SaveToCheck { path: &path, bytes: &bytes, beside: &beside }, codec_root)? else
        {
            let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
            return cut_off_error(&path, size).map_or(Ok(None), |error| return Err(error));
        };
        return Ok(Some(Self {
            kind: ChecklistKind::of(&checklist),
            report: checklist.report(&ManualMarks::default()),
            progress: checklist.progress,
        }));
    }

    /// The checklist that is shown, as it was evaluated.
    pub fn of_shown(checklist: &SaveChecklist, report: &ProgressReport) -> Self
    {
        return Self {
            kind: ChecklistKind::of(checklist),
            progress: checklist.progress.clone(),
            report: report.clone(),
        };
    }

    pub fn evaluated(&self) -> Evaluated<'_>
    {
        return Evaluated { progress: &self.progress, report: &self.report };
    }

    /// The game's own percentage, as people read it.
    pub fn game_percent_text(&self) -> Option<String>
    {
        return self.report.game_percent_text();
    }

    /// How long the game was played up to the save, when its package says.
    pub fn played_text(&self) -> Option<String>
    {
        return self.report.played_text();
    }

    /// Which story the save belongs to, in a game that has several.
    pub fn campaign(&self) -> Option<&Campaign>
    {
        return self.report.campaign.as_ref();
    }

    /// What the game calls the save, when its package says.
    pub fn save_name(&self) -> Option<&str>
    {
        return self.report.save_name.as_deref();
    }
}

/// A save of the set with its checklist.
struct ReadSave
{
    kept: KeptSave,
    reading: Arc<SaveReading>,
}

/// How many items further on a save is that surely follows another one.
const SHORT_WAY: usize = 5;

/// A save as a step of a playthrough.
struct Step<'a>
{
    reading: &'a SaveReading,
    /// What the save set says of it. A shown save can be from elsewhere.
    kept: Option<&'a KeptSave>,
    done: usize,
    went_back: &'a [WentBack],
}

impl<'a> Step<'a>
{
    fn new(reading: &'a SaveReading, kept: Option<&'a KeptSave>, history: &'a SaveHistory) -> Self
    {
        return Self { reading, kept, done: done_on_the_way(reading.evaluated()), went_back: history.went_back() };
    }

    /// An edit may take anything back, and leaves the file its name.
    fn is_edited_to(&self, later: &Self) -> bool
    {
        return self.kept.zip(later.kept).is_some_and(|(this, later)| {
            return later.is_edited && this.place.slot() == later.place.slot();
        });
    }

    /// Whether the player went back to a save from before this one, and only
    /// then on to `later`.
    fn is_left_behind(&self, later: &Self) -> bool
    {
        return self.kept.zip(later.kept).is_some_and(|(this, later)| return is_left_behind(self.went_back, this, later));
    }

    /// Whether the player can have gone on from this save to `later`.
    fn can_lead_to(&self, later: &Self) -> bool
    {
        return !self.is_left_behind(later)
            && (self.is_edited_to(later) || can_lead_to(self.reading.evaluated(), later.reading.evaluated()));
    }

    /// Whether nothing else can lie between this save and `later`.
    fn is_shortly_before(&self, later: &Self) -> bool
    {
        let is_short = later.done.saturating_sub(self.done) <= SHORT_WAY;
        return (is_short || self.is_edited_to(later)) && self.can_lead_to(later);
    }

    /// Whether the player went on from this save to `later`. A game that was
    /// just begun has nothing yet that another playthrough lacks, so it can
    /// lead to nearly every save. It did not when a save of `older`, those
    /// before `later`, is further on, leads there too and has no way to here.
    fn goes_on_to(&self, later: &Self, older: &[Self]) -> bool
    {
        if self.is_shortly_before(later)
        {
            return true;
        }
        let is_of_another = |other: &Self| {
            return other.done > self.done && other.can_lead_to(later) && !other.can_lead_to(self);
        };
        return self.can_lead_to(later) && !older.iter().any(is_of_another);
    }
}

/// Which of `steps`, the oldest first, belong to the playthrough of the one at
/// `shown`. Each is held against the nearest one that does.
fn in_one_playthrough(steps: &[Step<'_>], shown: usize) -> Vec<bool>
{
    let goes_on = |earlier: usize, later: usize| {
        let older = steps.get(..later).unwrap_or_default();
        return steps.get(earlier).zip(steps.get(later)).is_some_and(|(earlier, later)| return earlier.goes_on_to(later, older));
    };
    let mut members = BTreeSet::from([shown]);
    let mut nearest = shown;
    for earlier in (0..shown).rev()
    {
        if goes_on(earlier, nearest)
        {
            members.insert(earlier);
            nearest = earlier;
        }
    }
    nearest = shown;
    for later in shown.saturating_add(1)..steps.len()
    {
        // The player went back to a save from before this one, and on from there.
        let is_left_behind = steps.get(later).zip(steps.get(nearest)).is_some_and(|(step, nearest)| {
            let after = steps.get(later..).unwrap_or_default();
            return after.iter().any(|newer| return step.is_left_behind(newer) && nearest.can_lead_to(newer));
        });
        if !is_left_behind && goes_on(nearest, later)
        {
            members.insert(later);
            nearest = later;
        }
    }
    return (0..steps.len()).map(|index| return members.contains(&index)).collect();
}

/// How many saves of the same checklist are held against a save to find the one
/// before it, and how many are read for that. A save set of a game with episodes
/// holds the saves of all of them.
const LOOKED_AT: usize = 16;
const READ_AT_MOST: usize = 80;

/// The save the player had before the shown one of the history, with its
/// checklist. Those of another game or playthrough and those that cannot be
/// read are passed over.
pub fn save_before(
    history: &SaveHistory,
    shown: ShownSave<'_>,
    read: impl Fn(&SavePlace) -> Result<Arc<SaveReading>, String>,
) -> Option<(KeptSave, Arc<SaveReading>)>
{
    let content = history.content_of(shown.place?)?;
    let timeline = history.saves();
    let at = timeline.iter().position(|kept| return kept.content == content)?;
    let own = Step::new(shown.reading, timeline.get(at), history);
    // The newest first. Once one is surely the save before, none older counts.
    let mut older: Vec<ReadSave> = Vec::new();
    for kept in timeline.iter().take(at).rev().filter(|kept| return !kept.is_taken_back).take(READ_AT_MOST)
    {
        let Ok(reading) = read(&kept.place) else
        {
            continue;
        };
        if reading.kind != shown.reading.kind
        {
            continue;
        }
        let is_the_one = Step::new(&reading, Some(kept), history).is_shortly_before(&own);
        older.push(ReadSave { kept: kept.clone(), reading });
        if is_the_one || older.len() >= LOOKED_AT
        {
            break;
        }
    }
    let steps: Vec<Step<'_>> = older.iter().map(|save| return save.step(history)).collect();
    let found = steps.iter().position(|step| return step.goes_on_to(&own, &steps))?;
    return older.into_iter().nth(found).map(|save| return (save.kept, save.reading));
}

/// How many saves that tell nothing new are passed over.
const PASSED_OVER: usize = 12;

/// The last save before the shown one from which something `differs`: people save
/// twice in a row. Where none of the latest does, it is the save before.
pub fn save_before_a_change(
    history: &SaveHistory,
    shown: ShownSave<'_>,
    read: impl Fn(&SavePlace) -> Result<Arc<SaveReading>, String>,
    differs: impl Fn(&SaveReading) -> bool,
) -> Option<(KeptSave, Arc<SaveReading>)>
{
    let before = save_before(history, shown, &read)?;
    let mut nearest = Some(before.clone());
    for _ in 0..PASSED_OVER
    {
        let Some((kept, reading)) = nearest else
        {
            break;
        };
        if differs(&reading)
        {
            return Some((kept, reading));
        }
        nearest = save_before(history, ShownSave { place: Some(&kept.place), reading: &reading }, &read);
    }
    return Some(before);
}

impl ReadSave
{
    fn step<'a>(&'a self, history: &'a SaveHistory) -> Step<'a>
    {
        return Step::new(&self.reading, Some(&self.kept), history);
    }
}

/// One save on the way.
#[derive(Clone, Debug)]
pub struct ProgressAtSave
{
    pub kept: KeptSave,
    /// The game's own percentage, as a number and as people read it.
    pub game_percent: Option<(f64, String)>,
    pub done: usize,
    pub total: usize,
    pub needed: Option<NeededPart>,
    /// What changed since the save before; nothing for the first one.
    pub changed: Vec<ChangedItem>,
    /// What is further along since the save before, or less far, without being done.
    pub moved: Vec<MovedItem>,
}

/// A save that is not part of it, and why.
#[derive(Clone, Debug)]
pub struct LeftOutSave
{
    pub kept: KeptSave,
    pub reason: String,
}

/// The saves of one game, the oldest first.
#[derive(Clone, Debug, Default)]
pub struct HistoryProgress
{
    pub saves: Vec<ProgressAtSave>,
    pub left_out: Vec<LeftOutSave>,
}

/// Why a save is no point of the line.
const OTHER_GAME: &str = "of another game or episode";
const OTHER_PLAYTHROUGH: &str = "of another playthrough";
const TAKEN_BACK: &str = "an edit that was taken back";

/// The save whose story is told.
#[derive(Clone, Copy, Debug)]
pub struct ShownSave<'a>
{
    /// Where it is. For a save that the history does not have the newest one
    /// of the history that leads up to it stands in.
    pub place: Option<&'a SavePlace>,
    pub reading: &'a SaveReading,
}

impl HistoryProgress
{
    /// Follow the saves of `history` that have the same checklist as `shown`
    /// and belong to its playthrough. `read` gives each save's checklist, or
    /// why there is none.
    pub fn follow(
        history: &SaveHistory,
        shown: ShownSave<'_>,
        mut read: impl FnMut(&KeptSave) -> Result<Arc<SaveReading>, String>,
    ) -> Self
    {
        let mut progress = Self::default();
        let mut saves: Vec<ReadSave> = Vec::new();
        let content = shown.place.and_then(|save| return history.content_of(save));
        for kept in history.saves().iter().cloned()
        {
            if kept.is_taken_back && Some(kept.content.as_path()) != content
            {
                progress.left_out.push(LeftOutSave { kept, reason: TAKEN_BACK.to_string() });
                continue;
            }
            match read(&kept)
            {
                Ok(reading) if reading.kind == shown.reading.kind => saves.push(ReadSave { kept, reading }),
                Ok(_) => progress.left_out.push(LeftOutSave { kept, reason: OTHER_GAME.to_string() }),
                Err(reason) => progress.left_out.push(LeftOutSave { kept, reason }),
            }
        }
        let at = saves.iter().position(|save| return Some(save.kept.content.as_path()) == content);
        let steps: Vec<Step<'_>> = saves.iter().map(|save| return save.step(history)).collect();
        let at = at.or_else(|| {
            let own = Step::new(shown.reading, None, history);
            return steps.iter().rposition(|step| return step.goes_on_to(&own, &steps));
        });
        let belong = at.map_or_else(|| return vec![false; steps.len()], |at| return in_one_playthrough(&steps, at));
        let mut before: Option<Arc<SaveReading>> = None;
        for (ReadSave { kept, reading }, belongs) in saves.into_iter().zip(belong)
        {
            if !belongs
            {
                progress.left_out.push(LeftOutSave { kept, reason: OTHER_PLAYTHROUGH.to_string() });
                continue;
            }
            let categories = &reading.report.categories;
            progress.saves.push(ProgressAtSave {
                kept,
                game_percent: reading
                    .report
                    .game_percent
                    .as_ref()
                    .and_then(serde_json::Value::as_f64)
                    .zip(reading.report.game_percent_text()),
                done: categories.iter().map(|category| return category.done).sum(),
                total: categories.iter().map(|category| return category.total).sum(),
                needed: reading.progress.needed_in_all(&reading.report),
                changed: before
                    .as_ref()
                    .map(|before| return changed_items(before.evaluated(), reading.evaluated()))
                    .unwrap_or_default(),
                moved: before
                    .as_ref()
                    .map(|before| return moved_items(before.evaluated(), reading.evaluated()))
                    .unwrap_or_default(),
            });
            before = Some(reading);
        }
        progress.left_out.sort_by_key(|save| return save.kept.written_unix);
        return progress;
    }

    /// Why no save is part of it; `None` when some are.
    pub fn why_empty(&self, source: &HistorySource) -> Option<String>
    {
        if !self.saves.is_empty()
        {
            return None;
        }
        let has_others = self.left_out.iter().any(|save| return save.reason == OTHER_PLAYTHROUGH);
        return Some(match (source, has_others)
        {
            (HistorySource::Set(set), true) => format!("The shown save is not from the save set `{set}`, and no save there leads up to it."),
            (HistorySource::Set(set), false) => format!("The save set `{set}` holds no save of this game."),
            (HistorySource::Folder { .. }, true) =>
            {
                "The shown save is neither in the save folder nor in a backup of it, and no save there leads up to it.".to_string()
            }
            (HistorySource::Folder { .. }, false) => "Neither the save folder nor a backup of it holds a save of this game.".to_string(),
        });
    }
}

#[cfg(test)]
mod tests;
