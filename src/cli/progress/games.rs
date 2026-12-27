//! `progress --games`: where the player is in every installed game.

use crate::capabilities::progress::{Deadline, PartState, ProgressReport, StoryItem, StoryStanding};
use crate::cli::print_json_report;
use crate::prelude::{AppError, Path, PathBuf};
use crate::reporting::human_datetime;
use crate::workspace::game_standings::{GameStanding, SaveStanding, game_folders, game_standings};

/// This many names are written out; the rest is a number.
const NAMES_LISTED: usize = 4;

/// One game as `progress --games --json` prints it.
#[derive(serde::Serialize)]
struct PrintedGame<'g>
{
    game: &'g str,
    name: &'g str,
    root: &'g str,
    #[serde(skip_serializing_if = "Option::is_none")]
    save: Option<PrintedSave<'g>>,
    /// Why there is no save to tell about.
    #[serde(skip_serializing_if = "Option::is_none")]
    problem: Option<String>,
}

#[derive(serde::Serialize)]
struct PrintedSave<'g>
{
    save: &'g str,
    #[serde(skip_serializing_if = "Option::is_none")]
    written_unix: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    game_percent: Option<String>,
    done: usize,
    total: usize,
    /// What is left and nothing in the story shuts.
    can_be_done_now: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    story: Option<PrintedStory<'g>>,
}

#[derive(serde::Serialize)]
struct PrintedStory<'g>
{
    parts: &'g [crate::capabilities::progress::PartStanding],
    ends_next: Option<Deadline>,
}

/// `folders` are searched for games, or without one those the manager knows.
pub(super) fn print_games(folders: &[PathBuf], install_root: &Path, json: bool) -> Result<(), AppError>
{
    let standings = if folders.is_empty() { game_standings(&game_folders(install_root)) } else { game_standings(folders) };
    if json
    {
        return print_json_report(&standings.iter().map(printed).collect::<Vec<_>>());
    }
    if standings.is_empty()
    {
        println!("no supported game was found; name the folder the games lie in with --roots");
    }
    for standing in &standings
    {
        let is_there_twice = standings.iter().filter(|other| return other.install.display_name == standing.install.display_name).count() > 1;
        for line in lines_of(standing, is_there_twice)
        {
            println!("{line}");
        }
    }
    return Ok(());
}

fn printed(standing: &GameStanding) -> PrintedGame<'_>
{
    let save = standing.save.as_ref().ok().and_then(Option::as_ref);
    return PrintedGame {
        game: standing.install.adapter.as_str(),
        name: &standing.install.display_name,
        root: &standing.install.root,
        save: save.map(printed_save),
        problem: problem_of(standing),
    };
}

fn printed_save(save: &SaveStanding) -> PrintedSave<'_>
{
    let (done, total) = counted(&save.report);
    return PrintedSave {
        save: &save.place,
        written_unix: save.written_unix,
        game_percent: save.report.game_percent_text(),
        done,
        total,
        can_be_done_now: open_now(&save.report),
        story: save.report.story.as_ref().map(|story| return PrintedStory {
            parts: &story.parts,
            ends_next: next_to_end(story),
        }),
    };
}

fn problem_of(standing: &GameStanding) -> Option<String>
{
    return match &standing.save
    {
        Ok(Some(_)) => None,
        Ok(None) => Some("no save was found".to_string()),
        Err(error) => Some(error.to_string()),
    };
}

/// What is done, of everything the checklist has.
fn counted(report: &ProgressReport) -> (usize, usize)
{
    return report.categories.iter().fold((0, 0), |(done, total): (usize, usize), category| {
        return (done.saturating_add(category.done), total.saturating_add(category.total));
    });
}

/// How many of the items that are left can be done at this point of the story.
fn open_now(report: &ProgressReport) -> usize
{
    let is_shut = |category: &str, item: &str| {
        return report.story.as_ref().and_then(|story| return story.of(category, item)).is_some_and(|standing| {
            return standing.availability.is_shut();
        });
    };
    return report
        .categories
        .iter()
        .map(|category| return category.missing_items.iter().filter(|item| return !is_shut(&category.id, &item.id)).count())
        .sum();
}

/// What the story takes away first. What may happen at any time, or never, is no
/// step of it and only told when there is nothing else.
fn next_to_end(story: &StoryStanding) -> Option<Deadline>
{
    let mut deadlines = story.deadlines();
    deadlines.sort_by_key(|deadline| return (deadline.ending.at_any_time, deadline.ending.away));
    return deadlines.into_iter().next();
}

/// What is printed for one game, which is named with its folder when there are
/// two of it.
fn lines_of(standing: &GameStanding, with_folder: bool) -> Vec<String>
{
    let install = &standing.install;
    let folder = Path::new(&install.root).file_name().filter(|_| return with_folder);
    let name = match folder
    {
        Some(folder) => format!("{} in {}", install.display_name, folder.to_string_lossy()),
        None => install.display_name.clone(),
    };
    let Ok(Some(save)) = &standing.save else
    {
        return vec![format!("{name}: {}", problem_of(standing).unwrap_or_default())];
    };
    let (done, total) = counted(&save.report);
    let of_the_game = save.report.game_percent_text().map_or_else(String::new, |percent| return format!("{percent}% in the game, "));
    let written = save.written_unix.map_or_else(String::new, |written| return format!(", saved {}", human_datetime(written)));
    let mut lines = vec![
        format!("{name}: {of_the_game}{done} of {total} things done, {} can be done now", open_now(&save.report)),
        format!("  save: {}{written}", save.place),
    ];
    let Some(story) = &save.report.story else
    {
        return lines;
    };
    let current: Vec<_> = story.parts.iter().filter(|part| return part.state == PartState::Current).collect();
    for part in &current
    {
        lines.push(format!("  {}: {} of {} missions, next: {}", part.name, part.done, part.total, names(part.next.iter())));
    }
    if current.is_empty() && story.next_mission.is_none()
    {
        lines.push("  the story is told".to_string());
    }
    lines.push(match next_to_end(story)
    {
        None => "  nothing is lost when the story moves on".to_string(),
        Some(end) =>
        {
            let things = end.items.iter().chain(&end.again).chain(&end.opening).chain(&end.never);
            format!("  ends next: {} with {}", names(things), end.ending.in_words())
        }
    });
    return lines;
}

fn names<'i>(items: impl Iterator<Item = &'i StoryItem>) -> String
{
    let names: Vec<&str> = items.map(|item| return item.name.as_str()).collect();
    let more = names.len().saturating_sub(NAMES_LISTED);
    let listed = names.into_iter().take(NAMES_LISTED).collect::<Vec<_>>().join(", ");
    return if more == 0 { listed } else { format!("{listed} and {more} more") };
}
