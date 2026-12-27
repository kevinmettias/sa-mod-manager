//! How far the player was in each save of a save set: the game's percentage and
//! the checklist, save by save, with what was done between two of them.

use crate::capabilities::progress::{
    ChangedItem, ChecklistKind, Evaluated, ManualMarks, NeededPart, ProgressLayout, ProgressReport, SaveChecklist,
    SaveToCheck, StoryStanding, can_lead_to, changed_items, done_on_the_way, load_checklist,
};
use crate::prelude::{AppError, BTreeSet, Path, PathBuf};
use crate::workspace::save_sets::{ListedSetSave, SetSave};
use super::set_history::{KeptSave, SetHistory};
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

    /// Read a save of a save set with the file the game keeps beside it, as
    /// both were at the time.
    pub fn of(save: &SetSave, codec_root: &Path) -> Result<Self, AppError>
    {
        let bytes = save.read()?;
        let path = PathBuf::from(save.file_name());
        let beside = |name: &str| return save.read_beside(name);
        let checklist = load_checklist(&SaveToCheck { path: &path, bytes: &bytes, beside: &beside }, codec_root)?
            .ok_or_else(|| return AppError::Usage("no loaded game package can read it".to_string()))?;
        return Ok(Self {
            kind: ChecklistKind::of(&checklist),
            report: checklist.report(&ManualMarks::default()),
            progress: checklist.progress,
        });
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
}

impl<'a> Step<'a>
{
    fn new(reading: &'a SaveReading, kept: Option<&'a KeptSave>) -> Self
    {
        return Self { reading, kept, done: done_on_the_way(reading.evaluated()) };
    }

    /// An edit may take anything back, and leaves the file its name.
    fn is_edit_of(&self, other: &Self) -> bool
    {
        return self.kept.zip(other.kept).is_some_and(|(this, other)| {
            return (this.is_edited || other.is_edited) && this.listed.save.file == other.listed.save.file;
        });
    }

    /// Whether the player can have gone on from this save to `later`.
    fn can_lead_to(&self, later: &Self) -> bool
    {
        return self.is_edit_of(later) || can_lead_to(self.reading.evaluated(), later.reading.evaluated());
    }

    /// Whether nothing else can lie between this save and `later`.
    fn is_shortly_before(&self, later: &Self) -> bool
    {
        let is_short = later.done.saturating_sub(self.done) <= SHORT_WAY;
        return self.is_edit_of(later) || (is_short && self.can_lead_to(later));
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
        if goes_on(nearest, later)
        {
            members.insert(later);
            nearest = later;
        }
    }
    return (0..steps.len()).map(|index| return members.contains(&index)).collect();
}

/// How many saves are read to find the one before. A save set of a game with
/// episodes holds the saves of all of them.
const LOOKED_AT: usize = 16;

/// The save the player had before the shown one of the set, with its
/// checklist. Those of another game or playthrough and those that cannot be
/// read are passed over.
pub fn save_before(
    history: &SetHistory,
    game_root: &Path,
    shown: ShownSave<'_>,
    read: impl Fn(&SetSave) -> Result<Arc<SaveReading>, String>,
) -> Option<(ListedSetSave, Arc<SaveReading>)>
{
    let content = history.content_of(shown.in_set?)?;
    let timeline = history.timeline(game_root);
    let at = timeline.iter().position(|kept| return kept.listed.content == content)?;
    let own = Step::new(shown.reading, timeline.get(at));
    // The newest first. Once one is surely the save before, none older counts.
    let mut older: Vec<ReadSave> = Vec::new();
    for kept in timeline.iter().take(at).rev().take(LOOKED_AT)
    {
        let Ok(reading) = read(&kept.listed.save) else
        {
            continue;
        };
        if reading.kind != shown.reading.kind
        {
            continue;
        }
        let is_the_one = Step::new(&reading, Some(kept)).is_shortly_before(&own);
        older.push(ReadSave { kept: kept.clone(), reading });
        if is_the_one
        {
            break;
        }
    }
    let steps: Vec<Step<'_>> = older.iter().map(ReadSave::step).collect();
    let found = steps.iter().position(|step| return step.goes_on_to(&own, &steps))?;
    return older.into_iter().nth(found).map(|save| return (save.kept.listed, save.reading));
}

impl ReadSave
{
    fn step(&self) -> Step<'_>
    {
        return Step::new(&self.reading, Some(&self.kept));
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
pub struct SetProgress
{
    pub saves: Vec<ProgressAtSave>,
    pub left_out: Vec<LeftOutSave>,
}

/// Why a save is no point of the line.
const OTHER_GAME: &str = "of another game or episode";
const OTHER_PLAYTHROUGH: &str = "of another playthrough";

/// The save whose story is told.
#[derive(Clone, Copy, Debug)]
pub struct ShownSave<'a>
{
    /// Its place in the set. For a save from elsewhere the newest one of the
    /// set that leads up to it stands in.
    pub in_set: Option<&'a SetSave>,
    pub reading: &'a SaveReading,
}

impl SetProgress
{
    /// Follow the saves of `history` that have the same checklist as `shown`
    /// and belong to its playthrough. `read` gives each save's checklist, or
    /// why there is none.
    pub fn follow(
        history: &SetHistory,
        game_root: &Path,
        shown: ShownSave<'_>,
        mut read: impl FnMut(&KeptSave) -> Result<Arc<SaveReading>, String>,
    ) -> Self
    {
        let mut progress = Self::default();
        let mut saves: Vec<ReadSave> = Vec::new();
        for kept in history.timeline(game_root)
        {
            match read(&kept)
            {
                Ok(reading) if reading.kind == shown.reading.kind => saves.push(ReadSave { kept, reading }),
                Ok(_) => progress.left_out.push(LeftOutSave { kept, reason: OTHER_GAME.to_string() }),
                Err(reason) => progress.left_out.push(LeftOutSave { kept, reason }),
            }
        }
        let content = shown.in_set.and_then(|save| return history.content_of(save));
        let at = saves.iter().position(|save| return Some(save.kept.listed.content.as_path()) == content);
        let steps: Vec<Step<'_>> = saves.iter().map(ReadSave::step).collect();
        let at = at.or_else(|| {
            let own = Step::new(shown.reading, None);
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
            });
            before = Some(reading);
        }
        progress.left_out.sort_by_key(|save| return save.kept.listed.written_unix);
        return progress;
    }

    /// Why no save is part of it; `None` when some are.
    pub fn why_empty(&self, set: &str) -> Option<String>
    {
        if !self.saves.is_empty()
        {
            return None;
        }
        let has_others = self.left_out.iter().any(|save| return save.reason == OTHER_PLAYTHROUGH);
        return Some(if has_others
        {
            format!("The shown save is not from the save set `{set}`, and no save there leads up to it.")
        }
        else
        {
            format!("The save set `{set}` holds no save of this game.")
        });
    }
}

#[cfg(test)]
mod tests;
