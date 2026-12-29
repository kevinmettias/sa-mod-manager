//! Where the save stands in the story, over the checklist: the part that is
//! played, what can be played next, and what ends when the story moves on.

use eframe::egui::{self, RichText};
use super::{ChecklistAction, look_of};
use super::group_cards::{GroupSign, KindLeft};
use super::item_row::{ItemRow, about_item, facts_of_item, place_asked, sign_of_item, small_font};
use super::sections::{When, listed};
use super::super::cards::{card, heading};
use super::super::compact_text::{Piece, as_sentence};
use super::super::hint::{Explained, Hint, title_of_card};
use super::super::hints;
use super::super::icons::Icon;
use super::super::progress_marks::{progress_bar, share_of};
use super::super::state_marks::{availability_color, missed_color, urgency_color};
use super::super::super::theme::{self, colors};
use super::super::super::window::{Checklist, ChecklistFilter};
use crate::capabilities::progress::{Deadline, Ending, ItemStanding, PartStanding, PartState, StoryItem, StoryStanding, Urgency};

/// How many endings are listed that are not near yet.
const FAR_ENDINGS: usize = 3;

/// With so few the title of a warning names them, and with more it counts them.
const NAMES_IN_TITLE: usize = 3;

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

/// A warning in words: what is at stake, over what it ends or pauses with. The
/// names come first, for they are what the player has to do.
struct Warning
{
    at_stake: String,
    /// How many there are where the names are not listed, and what of it opens
    /// later; empty when there is nothing.
    later: String,
    until: &'static str,
    event: String,
}

impl Warning
{
    /// `Ann and Bea`, `until “The Green Sabre”, 2 missions away`.
    fn of(deadline: &Deadline) -> Self
    {
        let open_now: Vec<&StoryItem> = deadline.items.iter().chain(&deadline.again).collect();
        let opening: Vec<&StoryItem> = deadline.opening.iter().collect();
        let (items, later, until) = match (open_now.len(), opening.len())
        {
            (0, 0) => (deadline.never.iter().collect(), String::new(), if deadline.never.len() == 1 { "never opens after" } else { "never open after" }),
            (0, 1) => (opening, "opens later".to_string(), "until"),
            (0, _) => (opening, "open later".to_string(), "until"),
            (now, more) =>
            {
                let later = match more
                {
                    0 => String::new(),
                    1 => "1 more opens later".to_string(),
                    count => format!("{count} more open later"),
                };
                let until = match now
                {
                    _ if !deadline.ending.is_pause() => "until",
                    1 => "pauses with",
                    _ => "pause with",
                };
                (open_now, later, until)
            }
        };
        let (at_stake, count) = at_stake(&items);
        let later: Vec<String> = [count, later].into_iter().filter(|told| return !told.is_empty()).collect();
        return Self { at_stake, later: later.join(", "), until, event: event_in_words(&deadline.ending) };
    }

    /// All but what is at stake: `1 more opens later, until “The Green Sabre”, 2 missions away`.
    fn in_words(&self) -> String
    {
        let when = format!("{} {}", self.until, self.event);
        return if self.later.is_empty() { when } else { format!("{}, {when}", self.later) };
    }
}

/// The names of the few. The many are told by their category, when they have one in
/// common, and by how many they are.
fn at_stake(items: &[&StoryItem]) -> (String, String)
{
    let names: Vec<&str> = items.iter().map(|item| return item.name.as_str()).collect();
    return match names.as_slice()
    {
        [one] => ((*one).to_string(), String::new()),
        [first @ .., last] if names.len() <= NAMES_IN_TITLE => (format!("{} and {last}", first.join(", ")), String::new()),
        _ =>
        {
            let count = format!("{} items", names.len());
            let common = items.first().filter(|first| return items.iter().all(|item| return item.category_id == first.category_id));
            match common
            {
                Some(first) => (first.category.clone(), count),
                None => (count, String::new()),
            }
        }
    };
}

/// What it ends with and how far off that is, in one row of a narrow card. The
/// mission that decides it is named while it can be played, for that is the one to
/// leave alone.
fn event_in_words(ending: &Ending) -> String
{
    let name = &ending.name;
    return match &ending.decided_in
    {
        _ if ending.at_any_time => format!("“{name}”, at any time"),
        Some(mission) if ending.away == 0 => format!("“{name}”, decided in “{mission}”, open now"),
        None if ending.away == 0 => format!("“{name}”, open now"),
        _ => Ending { decided_in: None, ..ending.clone() }.in_words(),
    };
}

/// What the card warns of, the most urgent first.
struct Warnings<'a>
{
    /// What can be done now and the next few missions take away.
    soon: Vec<&'a Deadline>,
    /// What is no reason to hurry.
    later: Vec<&'a Deadline>,
    /// How many endings are not listed.
    further: usize,
}

impl<'a> Warnings<'a>
{
    /// Every ending and pause that is near, and the first endings that are not.
    fn of(deadlines: &'a [Deadline], pauses: &'a [Deadline]) -> Self
    {
        let is_near = |deadline: &&Deadline| return deadline.ending.urgency() < Urgency::Far;
        let is_open = |deadline: &Deadline| return !deadline.items.is_empty() || !deadline.again.is_empty();
        let (mut soon, others): (Vec<&Deadline>, Vec<&Deadline>) = deadlines.iter().partition(|deadline| return is_near(deadline) && is_open(deadline));
        soon.extend(pauses.iter().filter(is_near));
        // As far away as a pause, a loss for good stays before it.
        soon.sort_by_key(|deadline| return deadline.ending.away);
        let (mut later, far): (Vec<&Deadline>, Vec<&Deadline>) = others.into_iter().partition(is_near);
        let further = far.len().saturating_sub(FAR_ENDINGS);
        later.extend(far.into_iter().take(FAR_ENDINGS));
        return Self { soon, later, further };
    }
}

/// The card of a package that knows its story.
pub(super) fn story_card(ui: &mut egui::Ui, checklist: &Checklist) -> Option<ChecklistAction>
{
    let story = checklist.report.story.as_ref()?;
    return card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        let whole = ui.horizontal(|ui| {
            heading(ui, Icon::Flag, &hints::story::STORY);
            return ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| return ui.button("All missions")).inner;
        });
        let whole = whole.inner.explained(&hints::story::ALL_MISSIONS);
        let action = story_rows(ui, checklist, story);
        return if whole.clicked() { Some(ChecklistAction::ListMissions) } else { action };
    });
}

fn story_rows(ui: &mut egui::Ui, checklist: &Checklist, story: &StoryStanding) -> Option<ChecklistAction>
{
    let mut action = None;
    if let Some(told) = where_it_waits(story)
    {
        ui.label(told.name).explained(told);
    }
    for part in story.parts.iter().filter(|part| return part.state == PartState::Current)
    {
        action = current_part(ui, checklist, part).or(action.take());
    }
    if let Some(mission) = &story.next_mission
    {
        ui.horizontal_wrapped(|ui| {
            ui.weak("No mission can be played yet; the next:").explained(&hints::story::STORY_SHUT);
            action = item_link(ui, checklist, mission, None).or(action.take());
            let standing = story.of(&mission.category_id, &mission.id);
            ui.weak(standing.map(ItemStanding::in_words).unwrap_or_default()).explained(&hints::story::STORY_SHUT);
        });
    }
    ui.separator();
    action = warnings(ui, checklist, story).or(action.take());
    let missed = story.missed();
    if !missed.is_empty()
    {
        let text = match missed.len()
        {
            1 => "1 item can no longer be done in this save".to_string(),
            count => format!("{count} items can no longer be done in this save"),
        };
        let words = RichText::new(text.as_str()).color(theme::ink(ui, missed_color()));
        let link = ui.link(words).explained(hints::story::MISSED.named(text));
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
    let about = || return hints::story::STORY_PART.named(part.name.as_str()).now(as_sentence(&part_in_words(part)));
    ui.horizontal(|ui| {
        let count = theme::muted(ui, format!("{} of {}", part.done, part.total));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(count).explained(about());
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(theme::strong(ui, part.name.as_str(), theme::BODY_SIZE)).truncate()).explained(about());
            });
        });
    });
    let width = ui.available_width();
    progress_bar(ui, width, share_of(part.done, part.total)).explained(about());
    if part.next.is_empty()
    {
        return None;
    }
    let next = if part.next.len() == 1 { "Next mission" } else { hints::story::NEXT_MISSIONS.name };
    ui.label(theme::muted(ui, next)).explained(hints::story::NEXT_MISSIONS.named(next));
    for item in part.next.iter().take(NAMES_LISTED)
    {
        action = mission_row(ui, checklist, item).or(action);
    }
    if let Some(more) = part.next.len().checked_sub(NAMES_LISTED).filter(|more| return *more > 0)
    {
        ui.weak(format!("and {more} more")).explained(&hints::story::MORE_MISSIONS);
    }
    return action;
}

/// A mission that can be played next, with its giver, and below it at which hours it
/// can be started, where, and what it needs.
fn mission_row(ui: &mut egui::Ui, checklist: &Checklist, mission: &StoryItem) -> Option<ChecklistAction>
{
    let story = checklist.report.story.as_ref();
    let standing = story.and_then(|story| return story.of(&mission.category_id, &mission.id));
    let row = ItemRow {
        sign: sign_of_item(checklist, &mission.category_id, &mission.id, When::Now),
        name: &mission.name,
        person: story.and_then(|story| return story.giver_of(&mission.category_id, &mission.id)),
        below: conditions(ui, mission, standing),
        end: String::new(),
        end_color: colors(ui).muted,
        is_open: None,
    };
    let row = row.show(ui).explained_by(|ui| about_story_item(ui, checklist, mission));
    return place_asked(&row, checklist, &mission.category_id, &mission.id);
}

/// What to know before going there, what binds the most first; its category where
/// nothing is known.
fn conditions(ui: &egui::Ui, mission: &StoryItem, standing: Option<&ItemStanding>) -> Vec<Piece>
{
    let (colors, small) = (colors(ui), small_font());
    let Some(standing) = standing else
    {
        return vec![Piece::new(&mission.category, &small, colors.muted)];
    };
    let ends = standing.hint().map(|hint| {
        let color = availability_color(&standing.availability).map_or(colors.muted, |mark| return theme::ink(ui, mark));
        return Piece::new(hint, &small, color);
    });
    let facts = &standing.facts;
    let times = facts.opening_times();
    let told = times.iter().chain(&facts.needs).chain(&facts.place).map(|fact| return Piece::new(fact, &small, colors.muted));
    let mut pieces: Vec<Piece> = ends.into_iter().chain(told).collect();
    if pieces.is_empty()
    {
        pieces.push(Piece::new(&mission.category, &small, colors.muted));
    }
    return pieces;
}

/// What to say when no part of the story is played now.
fn where_it_waits(story: &StoryStanding) -> Option<&'static Hint>
{
    if story.parts.iter().any(|part| return part.state == PartState::Current)
    {
        return None;
    }
    return Some(if story.next_mission.is_some() { &hints::story::STORY_WAITS } else { &hints::story::STORY_TOLD });
}

/// What the story takes away: first what to do before it moves on, then the rest.
fn warnings(ui: &mut egui::Ui, checklist: &Checklist, story: &StoryStanding) -> Option<ChecklistAction>
{
    let (deadlines, pauses) = (story.deadlines(), story.pauses());
    let warnings = Warnings::of(&deadlines, &pauses);
    if warnings.soon.is_empty() && warnings.later.is_empty()
    {
        ui.weak("Nothing on this checklist is lost when the story moves on from here.").explained(&hints::story::NOTHING_LOST);
        return None;
    }
    let mut action = None;
    for (head, listed) in [(&hints::story::DO_BEFORE, &warnings.soon), (&hints::story::STILL_LOST, &warnings.later)]
    {
        if listed.is_empty()
        {
            continue;
        }
        ui.add_space(2.0);
        ui.label(theme::strong(ui, head.name, theme::BODY_SIZE)).explained(head);
        for deadline in listed
        {
            let warning = Warning::of(deadline);
            let row = warning_row(ui, checklist, &warning, deadline);
            let key = ("story_warning", &deadline.ending.key, &deadline.ending.again_after);
            let row = row.show_fold(ui, key, |ui| action = warning_details(ui, checklist, deadline).or(action.take()));
            let hint = if deadline.ending.is_pause() { &hints::story::PAUSES } else { &hints::story::ENDS };
            row.explained(hint.named(warning.at_stake.as_str()).now(as_sentence(&warning.in_words())));
        }
    }
    if warnings.further > 0
    {
        let further = match warnings.further
        {
            1 => "1 more ending lies further ahead".to_string(),
            more => format!("{more} more endings lie further ahead"),
        };
        let link = ui.link(further.as_str()).explained(hints::story::FURTHER_ENDINGS.named(further));
        if link.clicked()
        {
            action = Some(ChecklistAction::List(ChecklistFilter::Ending));
        }
    }
    return action;
}

/// The two lines of a warning. The colour of the second one says how soon it is; a
/// pause has none, because colour stands for a loss.
fn warning_row<'a>(ui: &egui::Ui, checklist: &'a Checklist, warning: &'a Warning, deadline: &Deadline) -> ItemRow<'a>
{
    let colors = colors(ui);
    let color = if deadline.ending.is_pause() { colors.muted } else { theme::ink(ui, urgency_color(deadline.ending.urgency())) };
    let event = Piece::new(format!("{} {}", warning.until, warning.event), &small_font(), color).or_shorter(&warning.event);
    return ItemRow {
        sign: sign_of_warning(checklist, deadline),
        name: &warning.at_stake,
        person: Some(warning.later.as_str()).filter(|later| return !later.is_empty()),
        below: vec![event],
        end: String::new(),
        end_color: colors.muted,
        is_open: None,
    };
}

/// The icon of the one item that is at stake, or the kinds of several.
fn sign_of_warning<'c>(checklist: &'c Checklist, deadline: &Deadline) -> Option<GroupSign<'c>>
{
    let open_now: Vec<&StoryItem> = deadline.items.iter().chain(&deadline.again).collect();
    let when = if open_now.is_empty() { When::Later } else { When::Now };
    let items = if open_now.is_empty() { deadline.opening.iter().chain(&deadline.never).collect() } else { open_now };
    if let [item] = items.as_slice()
    {
        return sign_of_item(checklist, &item.category_id, &item.id, when);
    }
    let categories = checklist.report.categories.iter().enumerate();
    let kinds = categories.filter_map(|(index, category)| {
        let left = items.iter().filter(|item| return item.category_id == category.id).count();
        let is_later = when == When::Later;
        let kind = KindLeft { look: look_of(checklist, index, &category.id), name: &category.name, left, now: if is_later { 0 } else { left }, is_later };
        return Some(kind).filter(|kind| return kind.left > 0);
    });
    let mut kinds: Vec<KindLeft<'c>> = kinds.collect();
    kinds.sort_by_key(|kind| return std::cmp::Reverse(kind.left));
    return Some(GroupSign::Kinds(kinds)).filter(|_| return !items.is_empty());
}

/// What folds out of a warning: everything it is about, to be shown on the map.
fn warning_details(ui: &mut egui::Ui, checklist: &Checklist, deadline: &Deadline) -> Option<ChecklistAction>
{
    let is_in_title = deadline.ending.away == 0 && !deadline.ending.at_any_time;
    if let Some(mission) = deadline.ending.decided_in.as_ref().filter(|_| return !is_in_title)
    {
        ui.label(theme::muted(ui, format!("Decided in “{mission}”."))).explained(&hints::story::DECIDED_IN);
    }
    if deadline.ending.is_pause()
    {
        ui.label(theme::muted(ui, format!("Open again after {}.", listed(&deadline.ending.again_after)))).explained(&hints::story::OPENS_AGAIN);
    }
    let kinds = [
        (None, &deadline.items),
        (Some(&hints::story::ENDS_AFTER_A_PAUSE), &deadline.again),
        (Some(&hints::story::ENDS_AFTER_OPENING), &deadline.opening),
        (Some(&hints::story::NEVER_OPENS), &deadline.never),
    ];
    let mut action = None;
    for (head, items) in kinds.into_iter().filter(|(_, items)| return !items.is_empty())
    {
        if let Some(head) = head
        {
            ui.weak(format!("{}:", head.name)).explained(head);
        }
        for item in items
        {
            action = item_link(ui, checklist, item, Some(&item.category)).or(action.take());
        }
    }
    return action;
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
    let name = name.explained_by(|ui| about_story_item(ui, checklist, item));
    if !checklist.mapped.contains(&item.category_id)
    {
        return None;
    }
    let name = name.on_hover_cursor(egui::CursorIcon::PointingHand);
    return name.clicked().then(|| {
        return ChecklistAction::ShowOnMap { category: item.category_id.clone(), item: item.id.clone() };
    });
}

/// The card of an item: when it can be done and what it needs, and what a click does
/// where the map has it.
fn about_story_item(ui: &mut egui::Ui, checklist: &Checklist, item: &StoryItem)
{
    let standing = checklist.report.story.as_ref().and_then(|story| return story.of(&item.category_id, &item.id));
    let worth = checklist.gains.of_item(&item.category_id, &item.id);
    if checklist.mapped.contains(&item.category_id)
    {
        about_item(ui, &item.name, standing, worth);
        return;
    }
    title_of_card(ui, &item.name);
    facts_of_item(ui, standing, worth);
}

#[cfg(test)]
mod tests
{
    use super::*;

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
                takes_back: false,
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
        let all: Vec<Deadline> = far.iter().chain(&near).cloned().collect();
        let shown = Warnings::of(&all, &[]);
        let away = |listed: &[&Deadline]| return listed.iter().map(|deadline| return deadline.ending.away).collect::<Vec<usize>>();
        assert_eq!(away(&shown.soon), [0, 1, 2, 3], "the next one stands first, and a near one is never cut off");
        assert_eq!((away(&shown.later), shown.further), (vec![4, 5, 6], 3));
    }

    #[test]
    fn what_can_be_done_now_is_urgent_and_what_opens_later_is_not()
    {
        let mut opens_later = deadline(1, 0);
        opens_later.opening = vec![item("Bea")];
        let deadlines = [opens_later, deadline(2, 1)];
        let mut pause = deadline(2, 1);
        pause.ending.again_after = vec!["Home".to_string()];
        let mut far_pause = pause.clone();
        far_pause.ending.away = 9;
        let pauses = [Deadline { ending: Ending { away: 0, ..pause.ending.clone() }, ..pause.clone() }, pause, far_pause];
        let shown = Warnings::of(&deadlines, &pauses);
        let told: Vec<(usize, bool)> = shown.soon.iter().map(|deadline| return (deadline.ending.away, deadline.ending.is_pause())).collect();
        assert_eq!(told, [(0, true), (2, false), (2, true)], "the nearest first, and a loss before a pause");
        assert_eq!(shown.later.len(), 1, "nothing can be done about it yet");
    }

    #[test]
    fn a_warning_names_what_is_at_stake_and_says_until_when()
    {
        let told = |deadline: &Deadline| {
            let warning = Warning::of(deadline);
            return (warning.at_stake, warning.later, format!("{} {}", warning.until, warning.event));
        };
        let is = |at_stake: &str, later: &str, until: &str| return (at_stake.to_string(), later.to_string(), until.to_string());
        let mut ending = deadline(2, 0);
        ending.items = vec![item("Ann")];
        assert_eq!(told(&ending), is("Ann", "", "until “Last”, 2 missions away"));
        ending.items = ["Ann", "Bea", "Cho"].map(item).to_vec();
        ending.opening = vec![item("Dee")];
        assert_eq!(told(&ending), is("Ann, Bea and Cho", "1 more opens later", "until “Last”, 2 missions away"));
        ending.opening.push(item("Eve"));
        ending.again = vec![item("Fay")];
        assert_eq!(told(&ending), is("Missions", "4 items, 2 more open later", "until “Last”, 2 missions away"));
        ending.again = vec![StoryItem { category_id: "races".to_string(), ..item("Fay") }];
        assert_eq!(told(&ending), is("4 items", "2 more open later", "until “Last”, 2 missions away"));
        ending.items.clear();
        assert_eq!(told(&ending), is("Fay", "2 more open later", "until “Last”, 2 missions away"));
        ending.again.clear();
        assert_eq!(told(&ending), is("Dee and Eve", "open later", "until “Last”, 2 missions away"));
        ending.never = std::mem::take(&mut ending.opening);
        assert_eq!(told(&ending), is("Dee and Eve", "", "never open after “Last”, 2 missions away"));
        let mut pause = deadline(0, 1);
        pause.ending.again_after = vec!["Home".to_string()];
        assert_eq!(told(&pause), is("Ann", "", "pauses with “Last”, open now"));
    }

    #[test]
    fn the_mission_that_decides_is_named_while_it_can_be_played()
    {
        let mut ending = deadline(3, 1).ending;
        ending.decided_in = Some("The Choice".to_string());
        assert_eq!(event_in_words(&ending), "“Last”, 3 missions away");
        ending.away = 0;
        assert_eq!(event_in_words(&ending), "“Last”, decided in “The Choice”, open now");
        ending.at_any_time = true;
        assert_eq!(event_in_words(&ending), "“Last”, at any time");
    }
}
