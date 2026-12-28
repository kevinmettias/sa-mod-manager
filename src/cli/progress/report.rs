//! Printing the checklist of one save, for people and as JSON.

use std::collections::BTreeMap;

use crate::capabilities::progress::{
    CategoryProgress, GameGain, ItemStanding, ItemSteps, ManualMarks, NeededPart, ProgressCategory, ProgressItem, ProgressReport, StoryStanding,
    unmarkable_items,
};
use crate::capabilities::UsedPackage;
use crate::cli::print_json_report;
use crate::prelude::AppError;
use super::{OpenedChecklist, Only};
use super::story::story_of;

/// What `progress --json` prints.
#[derive(serde::Serialize)]
struct PrintedChecklist<'r>
{
    #[serde(skip_serializing_if = "Option::is_none")]
    package: Option<&'r UsedPackage>,
    /// Where the save is, in words.
    save: &'r str,
    game_percent: Option<&'r serde_json::Value>,
    true_percent_by_item: f64,
    true_percent_by_category: f64,
    /// What the game's own 100% needs, when the package says it.
    #[serde(skip_serializing_if = "Option::is_none")]
    game_needs: Option<NeededPart>,
    categories: Vec<PrintedCategory>,
    /// The items `saves mark` cannot change in this save.
    cannot_mark: Vec<FixedItem>,
    /// How far the items are that are done in steps, by category and item.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    steps: &'r BTreeMap<String, ItemSteps>,
    /// What can be done at this point of the story, when the package says it.
    #[serde(skip_serializing_if = "Option::is_none")]
    story: Option<&'r StoryStanding>,
}

#[derive(serde::Serialize)]
struct PrintedCategory
{
    #[serde(flatten)]
    report: CategoryProgress,
    /// What the game's own 100% needs of it; left out when that is nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    game_needs: Option<NeededPart>,
    /// What it adds to the game's own percentage; left out when that is nothing
    /// or the package does not say it.
    #[serde(skip_serializing_if = "Option::is_none")]
    game_gain: Option<GameGain>,
}

#[derive(serde::Serialize)]
struct FixedItem
{
    category: String,
    item: String,
    reason: String,
}

pub(super) fn print_checklist(opened: &OpenedChecklist, only: Only, json: bool) -> Result<(), AppError>
{
    let checklist = &opened.checklist;
    let report = checklist.report(&ManualMarks::default());
    let gains = checklist.progress.game_gains(&report);
    let mut categories = printed_categories(&checklist.progress.categories, &report, &gains, only.needed);
    if only.now
    {
        keep_what_can_be_done(&mut categories, story_of(&report)?);
    }
    let game_needs = checklist.progress.needed_in_all(&report);
    if !json
    {
        print_for_people(opened, &report, &categories, game_needs.as_ref());
        return Ok(());
    }
    let is_printed = |id: &str| return categories.iter().any(|category| return category.report.id == id);
    let cannot_mark = unmarkable_items(&checklist.progress, &checklist.annotated)
        .into_iter()
        .filter(|((category, _), _)| return is_printed(category))
        .map(|((category, item), reason)| return FixedItem { category, item, reason })
        .collect();
    return print_json_report(&PrintedChecklist {
        package: report.package.as_ref(),
        save: &opened.place,
        game_percent: report.game_percent.as_ref(),
        true_percent_by_item: report.true_percent_by_item,
        true_percent_by_category: report.true_percent_by_category,
        game_needs,
        categories,
        cannot_mark,
        steps: &report.steps,
        story: report.story.as_ref(),
    });
}

/// Leave out the items whose time has not come or is over. The figures stay
/// those of the whole category.
fn keep_what_can_be_done(categories: &mut Vec<PrintedCategory>, story: &StoryStanding)
{
    for PrintedCategory { report, .. } in categories.iter_mut()
    {
        let can_be_done = |item: &ProgressItem| {
            return story.of(&report.id, &item.id).is_none_or(|standing| return !standing.availability.is_shut());
        };
        report.missing_items.retain(can_be_done);
        report.unknown_items.retain(can_be_done);
        report.left_out_items.clear();
    }
    categories.retain(|category| return !category.report.missing_items.is_empty() || !category.report.unknown_items.is_empty());
}

/// When an item can be done and what the package advises.
fn hint_of(story: Option<&StoryStanding>, category: &str, item: &str) -> Option<String>
{
    return story.and_then(|story| return story.of(category, item)).and_then(ItemStanding::hint_and_advice);
}

/// What there is to say of each open item of a category, behind its name.
struct OpenItems<'r>
{
    /// Each line, as far as its item, with what is said of the item alone.
    lines: Vec<(String, Option<String>)>,
    /// What would stand behind every one of them, to be told once.
    of_all: Option<String>,
    category: &'r CategoryProgress,
}

impl<'r> OpenItems<'r>
{
    fn of(category: &'r CategoryProgress, story: Option<&StoryStanding>) -> Self
    {
        let missing = category.missing_items.iter().map(|item| return ("missing", item, hint_of(story, &category.id, &item.id)));
        let unknown = category.unknown_items.iter().map(|item| {
            let why = category.unknown_reason.clone().or_else(|| return hint_of(story, &category.id, &item.id));
            return ("unknown", item, why);
        });
        let lines = missing.chain(unknown).map(|(state, item, hint)| return (format!("{state} {} ({})", item.id, item.name), hint));
        let mut lines: Vec<(String, Option<String>)> = lines.collect();
        let of_all = told_of_all(&lines);
        if of_all.is_some()
        {
            lines.iter_mut().for_each(|(_, hint)| *hint = None);
        }
        return Self { lines, of_all, category };
    }

    fn print(&self)
    {
        if let Some(hint) = &self.of_all
        {
            println!("  all that are open: {hint}");
        }
        for (item, hint) in &self.lines
        {
            println!("  {item}{}", hint.as_ref().map_or_else(String::new, |hint| return format!(" — {hint}")));
        }
        for item in &self.category.left_out_items
        {
            println!("  left out {} ({}) — this save has no record of it", item.id, item.name);
        }
    }
}

/// The hint that every line has; nothing when there is one line only.
fn told_of_all(lines: &[(String, Option<String>)]) -> Option<String>
{
    let [(_, first), others @ ..] = lines else
    {
        return None;
    };
    let is_shared = !others.is_empty() && others.iter().all(|(_, hint)| return hint == first);
    return first.clone().filter(|_| return is_shared);
}

/// Every category, or with `only_needed` those the game's own 100% needs, with
/// the items that are extra left out of them.
fn printed_categories(
    definitions: &[ProgressCategory],
    report: &ProgressReport,
    gains: &[Option<GameGain>],
    only_needed: bool,
) -> Vec<PrintedCategory>
{
    return definitions
        .iter()
        .zip(&report.categories)
        .zip(gains)
        .map(|((definition, report), gain)| {
            let game_needs = definition.needed_part(report);
            let report = if only_needed { definition.needed_report(report) } else { report.clone() };
            return PrintedCategory { report, game_needs, game_gain: *gain };
        })
        .filter(|category| return !only_needed || category.game_needs.is_some())
        .collect();
}

fn print_for_people(
    opened: &OpenedChecklist,
    report: &ProgressReport,
    categories: &[PrintedCategory],
    game_needs: Option<&NeededPart>,
)
{
    println!("save: {}", opened.place);
    if let Some(name) = &report.save_name
    {
        println!("called: {name}");
    }
    if let Some(package) = &report.package
    {
        println!("package: {} {} {}", package.id, package.version, package.content_identity);
    }
    if let Some(game_percent) = report.game_percent_text()
    {
        let other = opened.checklist.progress.other_game_percent(report);
        let other = other.map_or_else(String::new, |other| return format!(", and the checklist adds up to {other:.2}"));
        println!("game percent: {game_percent}{other}");
    }
    if let Some(played) = report.played_text()
    {
        println!("time played: {played}");
    }
    if let Some(needs) = game_needs
    {
        let weighed = if opened.checklist.progress.weighs_items() { "; its own figure gives some of them more than others" } else { "" };
        println!("what the game counts: {} of {} ({:.2}%){weighed}", needs.done, needs.total, needs.percent());
    }
    if let Some(steps) = opened.checklist.progress.best_gains_in_words(report)
    {
        println!("adds the most to it now: {steps}");
    }
    println!(
        "true percent: {:.2}% by item, {:.2}% by category",
        report.true_percent_by_item, report.true_percent_by_category
    );
    let tells_needed = opened.checklist.progress.tells_needed();
    for PrintedCategory { report: category, game_needs, game_gain } in categories
    {
        let needs = match game_needs
        {
            Some(part) => needs_in_words(part).unwrap_or_default(),
            None if tells_needed => ", not counted by the game".to_string(),
            None => String::new(),
        };
        println!(
            "{} ({}) {}/{} {:.2}% missing {} unknown {}{}{}",
            category.name,
            category.id,
            category.done,
            category.total,
            category.percent,
            category.missing,
            category.unknown,
            needs,
            game_gain.and_then(|gain| return gain.next_in_words()).map_or_else(String::new, |gain| return format!(", {gain} in the game")),
        );
        if let Some(note) = &category.not_counted
        {
            println!("  {note}");
        }
        if let Some(list) = report.story.as_ref().and_then(|story| return story.shopping_list(&category.id))
        {
            println!("  {}", list.in_words());
        }
        OpenItems::of(category, report.story.as_ref()).print();
    }
}

/// What to say of a category that has more items than the game needs.
fn needs_in_words(part: &NeededPart) -> Option<String>
{
    let any_of = part.any_of?;
    return Some(format!(", the game needs any {} of the {any_of}: {} done", part.total, part.done));
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn lines(hints: &[Option<&str>]) -> Vec<(String, Option<String>)>
    {
        return hints.iter().map(|hint| return ("missing a (A)".to_string(), hint.map(str::to_string))).collect();
    }

    #[test]
    fn what_stands_behind_every_open_item_is_told_once()
    {
        assert_eq!(told_of_all(&lines(&[Some("Call them"), Some("Call them")])).as_deref(), Some("Call them"));
        assert_eq!(told_of_all(&lines(&[Some("Call them"), Some("Go there")])), None, "each its own");
        assert_eq!(told_of_all(&lines(&[Some("Call them"), None])), None, "one has nothing to say");
        assert_eq!(told_of_all(&lines(&[Some("Call them")])), None, "one line needs no line above it");
        assert_eq!(told_of_all(&lines(&[None, None])), None);
        assert_eq!(told_of_all(&[]), None);
    }
}
