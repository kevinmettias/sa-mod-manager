//! `progress --story` and `--now`: what the save can do at this point of the
//! story, what ends soon, and what comes later.

use crate::capabilities::progress::{
    Availability, ItemStanding, ManualMarks, PartState, ProgressReport, StoryItem, StoryStanding, Waiting,
};
use crate::cli::print_json_report;
use crate::prelude::{AppError, BTreeSet};
use super::OpenedChecklist;

/// The story of the report, or why there is none to print.
pub(crate) fn story_of(report: &ProgressReport) -> Result<&StoryStanding, AppError>
{
    return report.story.as_ref().ok_or_else(|| {
        return AppError::Usage("the game's package does not say when the items can be done".to_string());
    });
}

pub(super) fn print_story(opened: &OpenedChecklist, json: bool) -> Result<(), AppError>
{
    let report = opened.checklist.report(&ManualMarks::default());
    let story = story_of(&report)?;
    if json
    {
        return print_json_report(&serde_json::json!({ "package": report.package, "save": opened.place, "story": story }));
    }
    println!("save: {}", opened.place);
    for part in &story.parts
    {
        let state = match part.state
        {
            PartState::Done => "done",
            PartState::Current => "now",
            PartState::Later => "later",
        };
        println!("{} ({state}): {} of {} missions", part.name, part.done, part.total);
        for mission in &part.next
        {
            let advice = story.of(&mission.category_id, &mission.id).and_then(ItemStanding::advice);
            println!("  next {}{}", in_line(mission), advice.map_or_else(String::new, |advice| return format!(" — {advice}")));
        }
    }
    if let Some(mission) = &story.next_mission
    {
        let when = story.of(&mission.category_id, &mission.id).map(ItemStanding::in_words).unwrap_or_default();
        println!("no mission can be played yet; the next: {} — {when}", in_line(mission));
    }
    let deadlines = story.deadlines();
    if deadlines.is_empty()
    {
        println!("nothing in this game is lost when the story moves on from here");
    }
    for deadline in &deadlines
    {
        println!("ends with {}:", deadline.ending.in_words());
        for item in &deadline.items
        {
            println!("  {}", in_line(item));
        }
        for item in &deadline.again
        {
            println!("  open now, closed for a while, then open again: {}", in_line(item));
        }
        for item in &deadline.opening
        {
            println!("  opens later: {}", in_line(item));
        }
        for item in &deadline.never
        {
            println!("  never opens then: {}", in_line(item));
        }
    }
    for pause in &story.pauses()
    {
        println!("pauses with {}:", pause.ending.pause_in_words());
        for item in &pause.items
        {
            println!("  {}", in_line(item));
        }
    }
    let missed = story.missed();
    if !missed.is_empty()
    {
        println!("can no longer be done:");
    }
    for item in &missed
    {
        let why = story.of(&item.category_id, &item.id).map(ItemStanding::in_words).unwrap_or_default();
        println!("  {} — {why}", in_line(item));
    }
    print_later(&report, story);
    if !story.done_too_early.is_empty()
    {
        println!("done before the story opens them, as this package tells it:");
    }
    for item in &story.done_too_early
    {
        println!("  {}", in_line(item));
    }
    return Ok(());
}

/// So many lines about things that wait for no mission are read; more of them,
/// such as the levels of every activity, are counted.
const LINES_BESIDE_THE_STORY: usize = 6;

/// What comes later, by what it waits for, the nearest first.
fn print_later(report: &ProgressReport, story: &StoryStanding)
{
    let mut waits: Vec<(usize, String, usize)> = Vec::new();
    let later: Vec<&Waiting> = story.items().filter_map(|(_, item)| return waiting_of(item)).collect();
    let beside: BTreeSet<String> = later.iter().filter(|waiting| return waiting.missions == 0).map(|waiting| return waiting.in_words()).collect();
    let is_counted = beside.len() > LINES_BESIDE_THE_STORY;
    for waiting in later.into_iter().filter(|waiting| return !is_counted || waiting.missions > 0)
    {
        let words = waiting.in_words();
        match waits.iter_mut().find(|(_, known, _)| return *known == words)
        {
            Some((.., count)) => *count = count.saturating_add(1),
            None => waits.push((waiting.away, words, 1)),
        }
    }
    waits.sort();
    if !waits.is_empty() || is_counted
    {
        println!("comes later:");
    }
    if is_counted
    {
        let counts = report.categories.iter().map(|category| {
            let standings = category.missing_items.iter().filter_map(|item| return story.of(&category.id, &item.id)).filter_map(waiting_of);
            return (category.name.as_str(), standings.filter(|waiting| return waiting.missions == 0).count());
        });
        let counts: Vec<String> = counts.filter(|(_, count)| return *count > 0).map(|(name, count)| return format!("{name} {count}")).collect();
        println!("  one after the other, without a mission: {}", counts.join(", "));
    }
    for (_, words, count) in waits
    {
        println!("  {count} after {words}");
    }
}

fn waiting_of(item: &ItemStanding) -> Option<&Waiting>
{
    return match &item.availability
    {
        Availability::Later(waiting) => Some(waiting),
        _ => None,
    };
}

fn in_line(item: &StoryItem) -> String
{
    return format!("{}: {} ({}:{})", item.category, item.name, item.category_id, item.id);
}
