//! How far the saves of a game are with its achievements.

use crate::capabilities::progress::{AchievementStanding, AchievementTies, ManualMarks, SaveToCheck, load_checklist};
use crate::prelude::{AppError, BTreeMap, BTreeSet, Path, Serialize};
use crate::workspace::save_editing::beside::read_beside_default_save;
use crate::workspace::{active_environment_root, play_history, read_active_profile, resolve_default_save};

/// How many saves are read to find one of each story of a game.
const MOST_SAVES: usize = 12;

/// One achievement as the save that says most about it has it.
#[derive(Clone, Debug, Serialize)]
pub struct SavedAchievement
{
    #[serde(flatten)]
    pub standing: AchievementStanding,
    /// Where that save is, in words.
    pub save: String,
    pub written_unix: Option<u64>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct SavedAchievements
{
    /// By achievement.
    pub each: BTreeMap<String, SavedAchievement>,
    /// Why a save says nothing.
    pub problems: Vec<String>,
}

/// How far the game in one folder is with its achievements: by the save it goes
/// on from, and for what belongs to another story of the game, by the newest
/// save of that story.
pub fn achievements_in_saves(game_root: &Path, ties: &AchievementTies) -> SavedAchievements
{
    let mut told = SavedAchievements::default();
    let mut open: BTreeSet<&str> = ties.tied_ids().collect();
    if let Err(error) = add_default_save(game_root, &mut told, &mut open)
    {
        told.problems.push(format!("the save that the game goes on from: {error}"));
    }
    if !open.is_empty() && !told.each.is_empty()
        && let Err(error) = add_older_saves(game_root, &mut told, &mut open)
    {
        told.problems.push(format!("the earlier saves: {error}"));
    }
    return told;
}

fn add_default_save(game_root: &Path, told: &mut SavedAchievements, open: &mut BTreeSet<&str>) -> Result<(), AppError>
{
    let Some(save) = resolve_default_save(game_root)? else
    {
        return Err(AppError::Usage("there is none yet".to_string()));
    };
    let beside = |name: &str| return read_beside_default_save(&save, name);
    let to_check = SaveToCheck { path: &save.path, bytes: &save.bytes, beside: &beside };
    return add_save(game_root, &to_check, (save.place(), save.written_unix), told, open);
}

fn add_older_saves(game_root: &Path, told: &mut SavedAchievements, open: &mut BTreeSet<&str>) -> Result<(), AppError>
{
    let Some(history) = play_history(game_root, &read_active_profile(game_root))? else
    {
        return Ok(());
    };
    let mut seen = BTreeSet::new();
    let newest_first = history.saves().iter().rev().filter(|kept| return seen.insert(kept.identity.clone()));
    for kept in newest_first.take(MOST_SAVES)
    {
        if open.is_empty()
        {
            break;
        }
        // One save that cannot be read says nothing about the others.
        let Ok(bytes) = kept.place.read() else
        {
            continue;
        };
        let path = kept.place.path();
        let beside = |name: &str| return kept.place.read_beside(name);
        let to_check = SaveToCheck { path: &path, bytes: &bytes, beside: &beside };
        let about = (path.display().to_string(), Some(kept.written_unix).filter(|written| return *written > 0));
        let _ = add_save(game_root, &to_check, about, told, open);
    }
    return Ok(());
}

/// Add what one save says of the achievements that are still `open`.
fn add_save(
    game_root: &Path,
    save: &SaveToCheck<'_>,
    (place, written_unix): (String, Option<u64>),
    told: &mut SavedAchievements,
    open: &mut BTreeSet<&str>,
) -> Result<(), AppError>
{
    let checklist = load_checklist(save, &active_environment_root(game_root))?
        .ok_or_else(|| return AppError::Usage(format!("no package has a checklist for {place}")))?;
    let report = checklist.report(&ManualMarks::default());
    let place = checklist.annotated.place_in_words(place);
    for standing in checklist.achievements(&report).unwrap_or_default()
    {
        if open.remove(standing.id.as_str())
        {
            told.each.insert(standing.id.clone(), SavedAchievement { standing, save: place.clone(), written_unix });
        }
    }
    return Ok(());
}
