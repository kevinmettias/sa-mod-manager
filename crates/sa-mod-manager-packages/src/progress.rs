//! The generic progress engine (G8): package checklist data evaluated against
//! one annotated save into per-category counts and true completion figures.

mod achievements;
mod amounts;
mod applies;
mod campaign;
mod change_check;
mod changes;
mod companions;
mod counts_while;
mod early;
mod element_state;
mod export;
mod field_rules;
mod game_gain;
mod item_counts;
mod item_fields;
mod item_patterns;
mod items;
mod known_places;
mod mark_schema;
mod marking;
mod marks;
mod names_in_short;
mod needed;
mod prices;
mod report;
mod save_fields;
mod save_states;
mod schema;
mod skills;
mod state;
mod state_schema;
mod steps;
mod story;
#[cfg(test)]
mod tests;

use crate::adapter_codecs::CodecSet;
use crate::AnnotatedLayout;
use crate::package_store::{PackageOutcome, PackageRecord, platform_packages};
use crate::save_layout::{UsedPackage, unique_package_layout};
use crate::world_map::LiveCounts;
use crate::prelude::{AppError, Path, fs};

pub use self::achievements::{AchievementStanding, AchievementTies, LeftForAchievement};
pub use self::campaign::Campaign;
pub use self::change_check::{AskedChanges, ChangeFinding, CheckedChanges, EditedField, FindingLevel, check_changes};
pub use self::changes::{
    ChangedItem, ChecklistKind, Evaluated, MovedItem, can_lead_to, changed_items, done_on_the_way, moved_items,
};
pub(crate) use self::companions::ReadBeside;
pub use self::export::{ExportFormat, ExportedChecklist, ExportedGroup, ExportedItem};
pub use self::game_gain::{GameGain, Gains, NextGain};
pub use self::item_counts::{SettledTotal, settled_totals};
pub use self::names_in_short::{ShortName, in_one_line, names_in_short};
pub use self::item_fields::{FieldItem, ItemFields, ListedCategory, common_name, items_label, record_of};
pub(crate) use self::item_patterns::matches_pattern;
pub use self::known_places::{KnownPlace, PlacedItems};
pub use self::marking::{
    CategoryMarks, FieldWrite, ItemMark, LinkedEdits, MarkOutcome, check_marks, marks_of_category, plan_marks, unmarkable_items,
};
pub use self::marks::ManualMarks;
pub use self::needed::NeededPart;
pub use self::prices::{Price, ShoppingList, Stashed};
pub use self::report::{CategoryProgress, ProgressReport, evaluate_progress};
#[cfg(any(test, feature = "test-support"))]
pub use self::schema::parse_progress;
pub use self::steps::{ItemSteps, NextStep};
pub use self::skills::{SkillGoal, SkillStanding, Training, time_in_words, train_next};
pub use self::schema::{ProgressCategory, ProgressItem, ProgressLayout, parse_progress_with_codecs};
pub use self::story::{Availability, Deadline, Ending, FactKind, Facts, Hours, ItemStanding, LowSkill, Milestone, MissedBy, PartStanding, PartState, StoryItem, StoryStanding, TimeOfDay, Urgency, Waiting, WhenRow, item_key};

/// One save to check, with the place its companion files are read from.
pub struct SaveToCheck<'a>
{
    pub path: &'a Path,
    pub bytes: &'a [u8],
    pub beside: &'a ReadBeside<'a>,
}

/// One save's checklist data: the save and the files beside it as the game's
/// package describes them, and the package's checklist.
#[derive(Debug)]
pub struct SaveChecklist
{
    pub annotated: AnnotatedLayout,
    pub progress: ProgressLayout,
    companions: self::companions::Companions,
    /// The save as it was read, once `annotated` counts along with the running game.
    saved: Option<AnnotatedLayout>,
}

/// How the running game stands beside its save, in things of the checklist.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BesideSave
{
    /// Done in the game and not in the save.
    pub not_saved: usize,
    /// Done in the save and not in the game, which has loaded another one then.
    pub only_saved: usize,
}

impl SaveChecklist
{
    /// Have the checklist say how the running game stands. Whatever the game was not asked
    /// for stays as the save has it.
    pub fn count_along(&mut self, counts: &LiveCounts)
    {
        let mut now = self.annotated.clone();
        if counts.put_into(&mut now)
        {
            let saved = std::mem::replace(&mut self.annotated, now);
            self.saved.get_or_insert(saved);
        }
    }

    /// Whether the running game stands otherwise than its save.
    #[must_use]
    pub fn counts_along(&self) -> bool
    {
        return self.saved.is_some();
    }

    /// What the save alone says, without the running game.
    #[must_use]
    pub fn saved(&self) -> &AnnotatedLayout
    {
        return self.saved.as_ref().unwrap_or(&self.annotated);
    }

    /// The report of the save alone; [`Self::report`] is that of the running game when the
    /// checklist counts along with it.
    #[must_use]
    pub fn report_of_save(&self, marks: &ManualMarks) -> ProgressReport
    {
        return self::report::evaluate_with_companions(&self.progress, self.saved(), &self.companions, marks);
    }

    /// How the game stands beside the save; `None` while nothing is different.
    #[must_use]
    pub fn beside_save(&self, now: &ProgressReport, marks: &ManualMarks) -> Option<BesideSave>
    {
        self.saved.as_ref()?;
        let saved = self.report_of_save(marks);
        let states = |report: &ProgressReport| -> Vec<bool> {
            let states = report.categories.iter().flat_map(|category| return category.item_states.iter());
            return states.map(|state| return *state == Some(true)).collect();
        };
        let mut beside = BesideSave::default();
        for (is_done, was_done) in states(now).into_iter().zip(states(&saved))
        {
            beside.not_saved = beside.not_saved.saturating_add(usize::from(is_done && !was_done));
            beside.only_saved = beside.only_saved.saturating_add(usize::from(was_done && !is_done));
        }
        return (beside != BesideSave::default()).then_some(beside);
    }

    /// The checklist report, with `marks` for the items the save leaves unknown.
    pub fn report(&self, marks: &ManualMarks) -> ProgressReport
    {
        return self::report::evaluate_with_companions(
            &self.progress,
            &self.annotated,
            &self.companions,
            marks,
        );
    }

    /// How far the save is with each achievement that the package ties to it, or
    /// nothing when the package says nothing about achievements.
    pub fn achievements(&self, report: &ProgressReport) -> Option<Vec<AchievementStanding>>
    {
        let ties = self.progress.achievements.as_ref()?;
        return Some(ties.in_save(&self.progress, &self.annotated, report));
    }
}

/// Load the checklist of one save: the save and the files beside it, read with
/// the layouts and progress data of the package that knows the save.
// multi-match-resolution: package save layout routing
pub fn load_checklist(
    save: &SaveToCheck<'_>,
    install_root: &Path,
) -> Result<Option<SaveChecklist>, AppError>
{
    let bytes = save.bytes;
    let file_name = save
        .path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let size = u64::try_from(bytes.len())
        .map_err(|_| AppError::Usage("save file is too large".to_string()))?;
    let packages = platform_packages()
        .ok_or_else(|| return AppError::Usage("the package folders cannot be read".to_string()))?;
    let Some((record, layout)) = unique_package_layout(&packages, &file_name, size)? else
    {
        return Ok(None);
    };
    let PackageOutcome::Loaded(package) = &record.outcome else
    {
        return Ok(None);
    };
    let codecs = &packages.codecs_of(&record.id);
    let Some(save_format) = layout.match_file(&file_name, size) else
    {
        return Ok(None);
    };
    let Some(progress) = read_progress(record, codecs, install_root)? else
    {
        return Err(AppError::Usage(format!(
            "package `{}` has no progress.toml",
            record.id
        )));
    };
    let is_companion = progress.categories.iter().any(|category| {
        return category
            .companion
            .as_ref()
            .is_some_and(|name| return name.eq_ignore_ascii_case(&file_name));
    });
    if is_companion
    {
        return Err(AppError::Usage(format!(
            "`{file_name}` is kept beside the saves and is read with each of them; choose one of the saves"
        )));
    }
    let mut annotated = save_format
        .interpret_with_codecs(bytes, codecs, install_root)
        .map_err(|err| AppError::Usage(format!("package `{}`: {err}", record.id)))?;
    annotated.package = Some(UsedPackage {
        id: record.id.clone(),
        version: package.version.clone(),
        content_identity: package.content_identity.clone(),
    });
    let progress = progress.for_save(&annotated);
    let companions = self::companions::CompanionReader {
        layout: &layout,
        codecs,
        install_root,
        beside: save.beside,
    }
    .read_all(&progress);
    return Ok(Some(SaveChecklist {
        annotated,
        progress,
        companions,
        saved: None,
    }));
}

/// The checklist of one package, or nothing when it has none.
fn read_progress(
    record: &PackageRecord,
    codecs: &CodecSet,
    install_root: &Path,
) -> Result<Option<ProgressLayout>, AppError>
{
    let path = record.directory.join("progress.toml");
    if !path.is_file()
    {
        return Ok(None);
    }
    let read = |path: &Path| {
        return fs::read_to_string(path)
            .map_err(|err| return AppError::Usage(format!("read {}: {err}", path.display())));
    };
    let in_package = |err: AppError| return record.file_problem(&err);
    let mut progress =
        parse_progress_with_codecs(&read(&path)?, Some(codecs), Some(install_root)).map_err(in_package)?;
    let story = record.directory.join("story.toml");
    if story.is_file()
    {
        progress.story = Some(self::story::parse_story(&read(&story)?, &progress).map_err(in_package)?);
    }
    let skills = record.directory.join("skills.toml");
    if skills.is_file()
    {
        progress.skills = Some(self::skills::parse_skills(&read(&skills)?, &progress).map_err(in_package)?);
    }
    let prices = record.directory.join("prices.toml");
    if prices.is_file()
    {
        progress.prices = Some(self::prices::parse_prices(&read(&prices)?, &progress).map_err(in_package)?);
    }
    let achievements = record.directory.join("achievements.toml");
    if achievements.is_file()
    {
        progress.achievements = Some(self::achievements::parse_achievements(&read(&achievements)?, &progress).map_err(in_package)?);
    }
    return Ok(Some(progress));
}

/// The categories of a `progress.toml`; nothing when it cannot be read without
/// the game's files.
pub(crate) fn category_ids(checklist: &str) -> Option<Vec<String>>
{
    let progress = parse_progress_with_codecs(checklist, None, None).ok()?;
    return Some(progress.categories.into_iter().map(|category| return category.id).collect());
}

/// Every item of a `progress.toml`, as `category/item`, when the file alone says
/// which there are.
pub(crate) fn item_keys(checklist: &str) -> Option<Vec<String>>
{
    let progress = parse_progress_with_codecs(checklist, None, None).ok()?;
    let keys = progress.categories.iter().flat_map(|category| return category.items.iter().map(|item| return item_key(&category.id, &item.id)));
    return Some(keys.collect());
}

/// Everyone who gives something in a `story.toml`, when its checklist can be read
/// without the game's files.
pub(crate) fn story_people(story: &str, checklist: &str) -> Option<Vec<String>>
{
    let progress = parse_progress_with_codecs(checklist, None, None).ok()?;
    return self::story::parse_story(story, &progress).ok().map(|story| return story.people().to_vec());
}

/// Whether a `story.toml` fits its `progress.toml`, for its error alone. A
/// checklist that cannot be read without the game's files settles nothing.
pub(crate) fn check_story(story: &str, checklist: &str) -> Result<(), AppError>
{
    return match parse_progress_with_codecs(checklist, None, None)
    {
        Ok(progress) => self::story::parse_story(story, &progress).map(drop),
        Err(_) => Ok(()),
    };
}

/// Whether a `skills.toml` fits its `progress.toml`, as [`check_story`] does.
pub(crate) fn check_skills(skills: &str, checklist: &str) -> Result<(), AppError>
{
    return match parse_progress_with_codecs(checklist, None, None)
    {
        Ok(progress) => self::skills::parse_skills(skills, &progress).map(drop),
        Err(_) => Ok(()),
    };
}

/// Whether a `prices.toml` fits its `progress.toml`, as [`check_story`] does.
pub(crate) fn check_prices(prices: &str, checklist: &str) -> Result<(), AppError>
{
    return match parse_progress_with_codecs(checklist, None, None)
    {
        Ok(progress) => self::prices::parse_prices(prices, &progress).map(drop),
        Err(_) => Ok(()),
    };
}

/// Whether an `achievements.toml` fits its `progress.toml`, as [`check_story`] does.
pub(crate) fn check_achievements(achievements: &str, checklist: &str) -> Result<(), AppError>
{
    return match parse_progress_with_codecs(checklist, None, None)
    {
        Ok(progress) => self::achievements::parse_achievements(achievements, &progress).map(drop),
        Err(_) => Ok(()),
    };
}

/// What a package says about the achievements of its game, without a save;
/// nothing when there is no such package, or it says nothing about them. Editions
/// of a game that share their saves have the checklist in a package of its own, so
/// the packages it depends on are asked after it.
pub fn load_achievement_ties(package_id: &str, install_root: &Path) -> Result<Option<AchievementTies>, AppError>
{
    let packages = platform_packages()
        .ok_or_else(|| return AppError::Usage("the package folders cannot be read".to_string()))?;
    let named = |id: &str| return packages.records().iter().find(|record| return record.id == id);
    let Some(own) = named(package_id) else
    {
        return Ok(None);
    };
    let shared = own.dependency_ids();
    for record in std::iter::once(own).chain(shared.iter().filter_map(|id| return named(id)))
    {
        let progress = read_progress(record, &packages.codecs_of(&record.id), install_root)?;
        if let Some(ties) = progress.and_then(|progress| return progress.achievements)
        {
            return Ok(Some(ties));
        }
    }
    return Ok(None);
}

/// The checklist of the package that an interpreted save was read with, as it
/// applies to that save; nothing when the package has none.
pub fn load_progress_of(
    annotated: &AnnotatedLayout,
    install_root: &Path,
) -> Result<Option<ProgressLayout>, AppError>
{
    let packages = platform_packages()
        .ok_or_else(|| return AppError::Usage("the package folders cannot be read".to_string()))?;
    let record = annotated
        .package
        .as_ref()
        .and_then(|used| return packages.records().iter().find(|record| return record.id == used.id));
    let Some(record) = record else
    {
        return Ok(None);
    };
    let progress = read_progress(record, &packages.codecs_of(&record.id), install_root)?;
    return Ok(progress.map(|progress| return progress.for_save(annotated)));
}
