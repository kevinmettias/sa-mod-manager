//! Where the save stands in the story, over the checklist: the part that is
//! played, what can be played next, and what ends when the story moves on.

use eframe::egui::{self, RichText};
use super::ChecklistAction;
use super::super::cards::{card, fold, heading};
use super::super::fact_table::{HINT_WIDTH, fact_table};
use super::super::icons::Icon;
use super::super::progress_marks::{progress_bar, share_of};
use super::super::state_marks::{availability_color, missed_color, urgency_color};
use super::super::super::theme::{self, colors};
use super::super::super::window::{Checklist, ChecklistFilter};
use crate::capabilities::progress::{Deadline, ItemStanding, PartStanding, PartState, StoryItem, StoryStanding, Urgency};

/// How many endings are listed that are not near yet.
const FAR_ENDINGS: usize = 3;

/// How many names of items a line lists before it counts the rest.
const NAMES_LISTED: usize = 4;

/// The part that is played, in words: `12 of 26 missions done; next: House Party`.
pub(super) fn part_in_words(part: &PartStanding) -> String
{
    let done = format!("{} of {} missions done", part.done, part.total);
    return match part.state
    {
        PartState::Done if part.done == part.total => format!("All {} missions done", part.total),
        PartState::Done => format!("{done}, the others can no longer be played"),
        PartState::Later => format!("{done}, comes later"),
        PartState::Current => format!("{done}; next: {}", names_in_words(&part.next)),
    };
}

/// The names of the first items and how many more there are.
fn names_in_words(items: &[StoryItem]) -> String
{
    let names: Vec<&str> = items.iter().take(NAMES_LISTED).map(|item| return item.name.as_str()).collect();
    let more = items.len().saturating_sub(names.len());
    let names = names.join(", ");
    return if more == 0 { names } else { format!("{names} and {more} more") };
}

/// What ends with a mission or a choice: `3 end with “The Green Sabre”, 2 missions away`.
fn deadline_in_words(deadline: &Deadline) -> String
{
    let with = deadline.ending.in_words();
    let say = |count: usize, one: &str, several: &str| return format!("{count} {}", if count == 1 { one } else { several });
    let open_now = deadline.items.len().saturating_add(deadline.again.len());
    return match (open_now, deadline.opening.len(), deadline.never.len())
    {
        (0, 0, never) => format!("{} if this happens: {with}", say(never, "never opens", "never open")),
        (0, later, _) => format!("{} with {with}", say(later, "opens later and ends", "open later and end")),
        (now, 0, _) => format!("{} with {with}", say(now, "ends", "end")),
        (now, later, _) => format!("{} with {with}; {} before that", say(now, "ends", "end"), say(later, "more opens", "more open")),
    };
}

/// The endings to show: every one that is near, and the first that are not.
fn shown_deadlines(deadlines: &[Deadline]) -> Vec<&Deadline>
{
    let is_near = |deadline: &&Deadline| return deadline.ending.urgency() < Urgency::Far;
    let near = deadlines.iter().filter(is_near);
    return near.chain(deadlines.iter().filter(|deadline| return !is_near(deadline)).take(FAR_ENDINGS)).collect();
}

/// The card of a package that knows its story.
pub(super) fn story_card(ui: &mut egui::Ui, checklist: &Checklist) -> Option<ChecklistAction>
{
    let story = checklist.report.story.as_ref()?;
    return card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.horizontal(|ui| heading(ui, Icon::Flag, "The story"));
        return story_rows(ui, checklist, story);
    });
}

fn story_rows(ui: &mut egui::Ui, checklist: &Checklist, story: &StoryStanding) -> Option<ChecklistAction>
{
    let mut action = None;
    if let Some(told) = where_it_waits(story)
    {
        ui.label(told);
    }
    for part in story.parts.iter().filter(|part| return part.state == PartState::Current)
    {
        action = current_part(ui, checklist, part).or(action.take());
    }
    if let Some(mission) = &story.next_mission
    {
        ui.horizontal_wrapped(|ui| {
            ui.weak("No mission can be played yet; the next:");
            action = item_link(ui, checklist, mission, None).or(action.take());
            let standing = story.of(&mission.category_id, &mission.id);
            ui.weak(standing.map(ItemStanding::in_words).unwrap_or_default());
        });
    }
    ui.separator();
    action = endings(ui, checklist, story).or(action.take());
    action = pauses(ui, checklist, story).or(action.take());
    let missed = story.missed();
    if !missed.is_empty()
    {
        let text = match missed.len()
        {
            1 => "1 item can no longer be done in this save".to_string(),
            count => format!("{count} items can no longer be done in this save"),
        };
        let link = ui.link(RichText::new(text).color(theme::ink(ui, missed_color()))).on_hover_text("List them");
        if link.clicked()
        {
            action = Some(ChecklistAction::List(ChecklistFilter::Missed));
        }
    }
    return action;
}

/// A part of the story that is played: how much of it is done, and the
/// missions that can be played next.
fn current_part(ui: &mut egui::Ui, checklist: &Checklist, part: &PartStanding) -> Option<ChecklistAction>
{
    let mut action = None;
    ui.horizontal(|ui| {
        let count = theme::muted(ui, format!("{} of {}", part.done, part.total));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(count);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(theme::strong(ui, part.name.as_str(), theme::BODY_SIZE)).truncate());
            });
        });
    });
    let width = ui.available_width();
    progress_bar(ui, width, share_of(part.done, part.total));
    if part.next.is_empty()
    {
        return None;
    }
    ui.label(theme::muted(ui, if part.next.len() == 1 { "Next mission" } else { "Next missions" }));
    for item in part.next.iter().take(NAMES_LISTED)
    {
        ui.horizontal(|ui| {
            Icon::ChevronRight.show(ui, 12.0, colors(ui).accent);
            action = item_link(ui, checklist, item, None).or(action.take());
            let story = checklist.report.story.as_ref();
            if let Some(person) = story.and_then(|story| return story.giver_of(&item.category_id, &item.id))
            {
                ui.label(theme::muted(ui, person));
            }
        });
    }
    if let Some(more) = part.next.len().checked_sub(NAMES_LISTED).filter(|more| return *more > 0)
    {
        ui.weak(format!("and {more} more"));
    }
    return action;
}

/// What to say when no part of the story is played now.
fn where_it_waits(story: &StoryStanding) -> Option<&'static str>
{
    if story.parts.iter().any(|part| return part.state == PartState::Current)
    {
        return None;
    }
    return Some(if story.next_mission.is_some() { "The story waits for something else" } else { "The story is told" });
}

fn endings(ui: &mut egui::Ui, checklist: &Checklist, story: &StoryStanding) -> Option<ChecklistAction>
{
    let deadlines = story.deadlines();
    if deadlines.is_empty()
    {
        ui.weak("Nothing on this checklist is lost when the story moves on from here.");
        return None;
    }
    let mut action = None;
    ui.add_space(2.0);
    let heading = if deadlines.iter().any(|deadline| return !deadline.items.is_empty())
    {
        "Do these before the story moves on"
    }
    else
    {
        "What can be lost later"
    };
    ui.label(theme::strong(ui, heading, theme::BODY_SIZE));
    let shown = shown_deadlines(&deadlines);
    for deadline in &shown
    {
        let color = theme::ink(ui, urgency_color(deadline.ending.urgency()));
        fold(wrapped_title(ui, deadline_in_words(deadline), color))
            .id_salt(("story_ending", &deadline.ending.key))
            // The few things that the next mission may take away are seen at once.
            .default_open(deadline.ending.urgency() == Urgency::Next && deadline.items.len() <= NAMES_LISTED)
            .show(ui, |ui| {
                for item in &deadline.items
                {
                    action = item_link(ui, checklist, item, Some(&item.category)).or(action.take());
                }
                if !deadline.again.is_empty()
                {
                    ui.weak("Open now, closed for a while, then open again until this:");
                }
                for item in &deadline.again
                {
                    action = item_link(ui, checklist, item, Some(&item.category)).or(action.take());
                }
                if !deadline.opening.is_empty()
                {
                    ui.weak("Open later and end with it, too:");
                }
                for item in &deadline.opening
                {
                    action = item_link(ui, checklist, item, Some(&item.category)).or(action.take());
                }
                if !deadline.never.is_empty()
                {
                    ui.weak("Would open afterwards, and never do then:");
                }
                for item in &deadline.never
                {
                    action = item_link(ui, checklist, item, Some(&item.category)).or(action.take());
                }
            });
    }
    let more = deadlines.len().saturating_sub(shown.len());
    if more > 0
    {
        let further = if more == 1 { "1 more ending lies further ahead".to_string() } else { format!("{more} more endings lie further ahead") };
        let link = ui.link(further).on_hover_text("List everything that can be done now and ends");
        if link.clicked()
        {
            action = Some(ChecklistAction::List(ChecklistFilter::Ending));
        }
    }
    return action;
}

/// What the next missions shut for a while.
fn pauses(ui: &mut egui::Ui, checklist: &Checklist, story: &StoryStanding) -> Option<ChecklistAction>
{
    let mut action = None;
    for pause in story.pauses().iter().filter(|pause| return pause.ending.urgency() < Urgency::Far)
    {
        let color = ui.visuals().text_color();
        fold(wrapped_title(ui, pause_in_words(pause), color))
            .id_salt(("story_pause", &pause.ending.key, &pause.ending.again_after))
            .show(ui, |ui| {
                for item in &pause.items
                {
                    action = item_link(ui, checklist, item, Some(&item.category)).or(action.take());
                }
            });
    }
    return action;
}

fn pause_in_words(pause: &Deadline) -> String
{
    let count = pause.items.len();
    return format!("{count} {} with {}", if count == 1 { "pauses" } else { "pause" }, pause.ending.pause_in_words());
}

/// The title of a header, which does not wrap by itself: these are sentences.
fn wrapped_title(ui: &egui::Ui, text: String, color: egui::Color32) -> std::sync::Arc<egui::Galley>
{
    let font = egui::TextStyle::Body.resolve(ui.style());
    let width = ui.available_width() - ui.spacing().indent - ui.spacing().button_padding.x * 2.0;
    return ui.painter().layout(text, font, color, width.max(ui.spacing().indent));
}

/// An item's name. A click shows it on the map, when it is there.
pub(super) fn item_link(ui: &mut egui::Ui, checklist: &Checklist, item: &StoryItem, before: Option<&str>) -> Option<ChecklistAction>
{
    let standing = checklist.report.story.as_ref().and_then(|story| return story.of(&item.category_id, &item.id));
    let text = match before
    {
        Some(before) => format!("{before}: {}", item.name),
        None => item.name.clone(),
    };
    let color = standing.and_then(|standing| return availability_color(&standing.availability));
    let text = RichText::new(text).color(color.map_or(ui.visuals().text_color(), |mark| return theme::ink(ui, mark)));
    let name = ui.add(egui::Label::new(text).selectable(false).sense(egui::Sense::click()));
    let name = match standing
    {
        Some(standing) => name.on_hover_ui(|ui| {
            ui.set_width(HINT_WIDTH);
            ui.label(theme::strong(ui, &item.name, theme::BODY_SIZE));
            fact_table(ui, standing, |_| return false);
        }),
        None => name,
    };
    if !checklist.mapped.contains(&item.category_id)
    {
        return None;
    }
    let name = name.on_hover_cursor(egui::CursorIcon::PointingHand);
    return name.clicked().then(|| {
        return ChecklistAction::ShowOnMap { category: item.category_id.clone(), item: item.id.clone() };
    });
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::capabilities::progress::Ending;

    fn item(name: &str) -> StoryItem
    {
        return StoryItem {
            category_id: "missions".to_string(),
            id: name.to_lowercase(),
            category: "Missions".to_string(),
            name: name.to_string(),
        };
    }

    fn deadline(away: usize, items: usize) -> Deadline
    {
        return Deadline {
            ending: Ending {
                key: "missions/last".to_string(),
                name: "Last".to_string(),
                decided_in: None,
                away,
                missions: away,
                at_any_time: false,
                again_after: Vec::new(),
                then: None,
            },
            items: vec![item("Ann"); items],
            again: Vec::new(),
            opening: Vec::new(),
            never: Vec::new(),
        };
    }

    #[test]
    fn a_part_of_the_story_is_told_in_words()
    {
        let part = |state: PartState, done: usize, next: &[&str]| {
            return part_in_words(&PartStanding {
                id: "island".to_string(),
                name: "The island".to_string(),
                state,
                done,
                total: 9,
                next: next.iter().map(|name| return item(name)).collect(),
            });
        };
        assert_eq!(part(PartState::Done, 9, &[]), "All 9 missions done");
        assert_eq!(part(PartState::Done, 8, &[]), "8 of 9 missions done, the others can no longer be played");
        assert_eq!(part(PartState::Later, 0, &[]), "0 of 9 missions done, comes later");
        assert_eq!(part(PartState::Current, 3, &["One", "Two"]), "3 of 9 missions done; next: One, Two");
        assert_eq!(
            part(PartState::Current, 3, &["One", "Two", "Three", "Four", "Five", "Six"]),
            "3 of 9 missions done; next: One, Two, Three, Four and 2 more"
        );
    }

    #[test]
    fn every_near_ending_is_shown_and_a_few_of_the_others()
    {
        let near: Vec<Deadline> = (0..4).map(|away| return deadline(away, 1)).collect();
        let far: Vec<Deadline> = (4..10).map(|away| return deadline(away, 1)).collect();
        let all: Vec<Deadline> = near.iter().chain(&far).cloned().collect();
        assert_eq!(shown_deadlines(&all).len(), 7);
        assert_eq!(shown_deadlines(&near).len(), 4);
        let near_but_last: Vec<Deadline> = far.iter().chain(near.first()).cloned().collect();
        let first = shown_deadlines(&near_but_last).first().map(|deadline| return deadline.ending.away);
        assert_eq!(first, Some(0), "a near ending is never cut off");
        assert_eq!(deadline_in_words(&deadline(2, 1)), "1 ends with “Last”, 2 missions away");
        assert_eq!(deadline_in_words(&deadline(0, 3)), "3 end with “Last”, which can be done now");
        let mut pause = deadline(0, 1);
        pause.ending.again_after = vec!["Home".to_string()];
        assert_eq!(pause_in_words(&pause), "1 pauses with “Last”, which can be done now, until “Home”");
        let mut later = deadline(5, 1);
        later.opening = vec![item("Bea"), item("Cho")];
        assert_eq!(deadline_in_words(&later), "1 ends with “Last”, 5 missions away; 2 more open before that");
        later.opening.truncate(1);
        assert_eq!(deadline_in_words(&later), "1 ends with “Last”, 5 missions away; 1 more opens before that");
        later.again = std::mem::take(&mut later.items);
        assert_eq!(deadline_in_words(&later), "1 ends with “Last”, 5 missions away; 1 more opens before that", "a pause is no later opening");
        later.opening.push(item("Cho"));
        later.again.clear();
        assert_eq!(deadline_in_words(&later), "2 open later and end with “Last”, 5 missions away");
        later.never = std::mem::take(&mut later.opening);
        assert_eq!(deadline_in_words(&later), "2 never open if this happens: “Last”, 5 missions away");
    }
}
