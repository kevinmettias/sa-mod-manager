//! The story as a road: each part with the card of all that opens in it, and below that its
//! missions in playing order. A mission tells what it opens, whom the player meets and what
//! can no longer be done after it. What is done, and what changes nothing, is folded away.

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, Shape, Stroke, Vec2, pos2, vec2};
use super::{CardRow, ChecklistAction, ItemGroup, ListMaps, look_of};
use super::group_cards::{CARD_HEIGHT, GroupSign, paint_sign};
use super::item_row::{facts_of_item, place_asked, sign_of_item};
use super::listing::{story_key, worth_in_figures};
use super::region_table::WantedList;
use super::sections::{When, when_of};
use super::super::cards::CARD_GAP;
use super::super::fact_table::{row, value};
use super::super::hint::{Explained, Hint, Said, hint_below, title_of_card};
use super::super::hints;
use super::super::icons::Icon;
use super::super::mod_tile::cut;
use super::super::state_marks::missed_color;
use super::super::super::theme::{self, Colors, colors};
use super::super::super::window::{Checklist, ManagerWindow};
use crate::capabilities::progress::{Availability, Milestone, PartState, StoryItem, StoryStanding};
use crate::capabilities::world_map::MarkerState;

/// The room of the rail before the cards and the missions, and where in it the rail is.
const RAIL_ROOM: f32 = 42.0;
const RAIL: f32 = 15.0;

const PART_NODE: f32 = 13.0;
const PART_GAP: f32 = 18.0;

const ROW_HEIGHT: f32 = 36.0;
const TILE: f32 = 22.0;

/// So many missions beside each other are worth a line that folds them away.
const LEAST_RUN: usize = 3;
const RUN_KEY: &str = "story-run:";

/// What the page opens on when the road is asked for: the mission that can be played.
pub(super) const NEXT_MISSION: &str = "story-next";

/// From this width on, what a mission changes stands beside its name, and where.
const BESIDE: f32 = 720.0;
const MARKS_FROM: f32 = 0.42;

/// What the end of a row takes, which says when.
const END_ROOM: f32 = 124.0;

const MARK_HEIGHT: f32 = 24.0;
const MARK_GAP: f32 = 6.0;
const MARK_TILE: f32 = 15.0;

/// The room of the word that stands for the marks which one line has no room for.
const REST_ROOM: f32 = 44.0;

/// How many names a hint lists before it counts the rest.
const NAMES_LISTED: usize = 12;

/// The first of these names and how many more there are.
fn first_names<'n>(names: impl ExactSizeIterator<Item = &'n str>) -> String
{
    let more = names.len().saturating_sub(NAMES_LISTED);
    let names = names.take(NAMES_LISTED).collect::<Vec<&str>>().join(", ");
    return if more == 0 { names } else { format!("{names} and {more} more") };
}

/// What stands on one line of the road.
#[derive(Debug, PartialEq)]
enum Line<'a>
{
    Mission(&'a Milestone, When),
    /// Missions that are told by their number, until the line is opened.
    Run
    {
        key: String,
        missions: &'a [Milestone],
        when: When,
        is_open: bool,
    },
}

/// The lines of one part.
fn lines<'a>(missions: &'a [Milestone], when: impl Fn(&Milestone) -> When, is_open: impl Fn(&str) -> bool) -> Vec<Line<'a>>
{
    // What can be folded away with others like it.
    let folds = |mission: &Milestone| {
        return match when(mission)
        {
            When::Done => Some(When::Done),
            When::Later if !mission.changes_something() => Some(When::Later),
            _ => None,
        };
    };
    let mut lines = Vec::new();
    for alike in missions.chunk_by(|one, next| return folds(one) == folds(next))
    {
        let run = alike.first().and_then(|first| return folds(first).map(|when| return (first, when)));
        let mut are_listed = true;
        if let Some((first, when)) = run.filter(|_| return alike.len() >= LEAST_RUN)
        {
            let key = format!("{RUN_KEY}{}", first.mission.key());
            are_listed = is_open(&key);
            lines.push(Line::Run { key, missions: alike, when, is_open: are_listed });
        }
        if are_listed
        {
            lines.extend(alike.iter().map(|mission| return Line::Mission(mission, when(mission))));
        }
    }
    return lines;
}

/// How a mission stands in this save.
fn when_played(story: &StoryStanding, mission: &StoryItem) -> When
{
    // What is done is not among the items that have a standing.
    let standing = story.of(&mission.category_id, &mission.id);
    return standing.map_or(When::Done, |standing| return when_of(MarkerState::Missing, Some(standing)));
}

/// What a mission changes, as it stands at its row.
#[derive(Debug, PartialEq)]
enum Mark<'a>
{
    /// Items of one category that can be done from then on, or no longer.
    Items
    {
        items: Vec<&'a StoryItem>,
        is_end: bool,
    },
    Person(&'a str),
}

/// The items by their category, in the order in which these come first. What a second
/// category has under the same name is told once.
fn by_category<'a>(items: &'a [StoryItem], is_end: bool) -> Vec<Mark<'a>>
{
    let mut kinds: Vec<Vec<&StoryItem>> = Vec::new();
    for (index, item) in items.iter().enumerate()
    {
        if items.iter().take(index).any(|before| return before.name == item.name && before.category_id != item.category_id)
        {
            continue;
        }
        match kinds.iter_mut().find(|kind| return kind.first().is_some_and(|first| return first.category_id == item.category_id))
        {
            Some(kind) => kind.push(item),
            None => kinds.push(vec![item]),
        }
    }
    return kinds.into_iter().map(|items| return Mark::Items { items, is_end }).collect();
}

/// What it takes stands first, for that cannot be made good.
fn marks_of(milestone: &Milestone) -> Vec<Mark<'_>>
{
    let people = milestone.people.iter().map(|name| return Mark::Person(name));
    return by_category(&milestone.ends, true).into_iter().chain(people).chain(by_category(&milestone.opens, false)).collect();
}

impl<'a> Mark<'a>
{
    /// The name of the only one, or else of the category and how many there are.
    fn words(&self) -> (&'a str, Option<usize>)
    {
        return match self
        {
            Self::Person(name) => (name, None),
            Self::Items { items, .. } => match items.as_slice()
            {
                [only] => (&only.name, None),
                [first, ..] => (&first.category, Some(items.len())),
                [] => ("", None),
            },
        };
    }

    fn hint(&self) -> &'static Hint
    {
        return match self
        {
            Self::Items { is_end: true, .. } => &hints::story::LAST_CHANCE,
            Self::Items { is_end: false, .. } => &hints::story::OPENS,
            Self::Person(_) => &hints::story::NEW_PERSON,
        };
    }

    /// What stands before the first of its kind.
    fn lead(&self) -> &'static str
    {
        return self.hint().name;
    }

    /// Its own hint, which names all that it stands for.
    fn said(&self) -> Said<'_>
    {
        let said = self.hint().named(self.words().0);
        return match self
        {
            Self::Person(name) => said.now(format!("{name} gives missions once this one is done.")),
            Self::Items { items, is_end } =>
            {
                let names = first_names(items.iter().map(|item| return item.name.as_str()));
                said.now(format!("{} {names}.", if *is_end { "This mission ends" } else { "This mission opens" }))
            }
        };
    }

    /// The place of the only one, or the list of the category.
    fn asked(&self, checklist: &Checklist) -> Option<ChecklistAction>
    {
        let Self::Items { items, .. } = self else
        {
            return None;
        };
        let first = items.first()?;
        if items.len() == 1 && checklist.mapped.contains(&first.category_id)
        {
            return Some(ChecklistAction::ShowOnMap { category: first.category_id.clone(), item: first.id.clone() });
        }
        return Some(ChecklistAction::ListRegion(WantedList { region: None, category: Some(first.category_id.clone()) }));
    }
}

/// A mark with its words laid out, and where it stands from the first one.
struct PlacedMark<'a, 'm>
{
    mark: &'m Mark<'a>,
    lead: Option<std::sync::Arc<egui::Galley>>,
    words: std::sync::Arc<egui::Galley>,
    count: Option<std::sync::Arc<egui::Galley>>,
    lead_at: egui::Pos2,
    place: Rect,
}

/// Put the marks beside each other, and below where a row is full. Returns their height too.
fn place_marks<'a, 'm>(ui: &egui::Ui, marks: &'m [Mark<'a>], width: f32) -> (Vec<PlacedMark<'a, 'm>>, f32)
{
    let colors = colors(ui);
    let small = FontId::proportional(theme::SMALL_SIZE);
    let lay = |text: String, color: Color32| return ui.painter().layout_no_wrap(text, small.clone(), color);
    let (mut at, mut before) = (Vec2::ZERO, "");
    let mut placed = Vec::new();
    for mark in marks
    {
        let lead = Some(mark.lead()).filter(|lead| return *lead != before).map(|lead| return lay(lead.to_string(), colors.faint));
        before = mark.lead();
        let (words, count) = mark.words();
        let most = (width - MARK_TILE - 30.0).max(40.0);
        let words = cut(ui, words, small.clone(), colors.text, most);
        let count = count.map(|count| return lay(count.to_string(), colors.muted));
        let lead_width = lead.as_ref().map_or(0.0, |lead| return lead.size().x + 8.0);
        let mark_width = MARK_TILE + 20.0 + words.size().x + count.as_ref().map_or(0.0, |count| return count.size().x + 6.0);
        // Its own word goes with it to the next row.
        let gap = if at.x > 0.0 && lead.is_some() { 6.0 } else { 0.0 };
        if at.x > 0.0 && at.x + gap + lead_width + mark_width > width
        {
            at = vec2(0.0, at.y + MARK_HEIGHT + MARK_GAP);
        }
        else
        {
            at.x += gap;
        }
        let lead_at = pos2(at.x, at.y + MARK_HEIGHT / 2.0);
        let place = Rect::from_min_size(pos2(at.x + lead_width, at.y), vec2(mark_width, MARK_HEIGHT));
        at.x = place.right() + MARK_GAP;
        placed.push(PlacedMark { mark, lead, words, count, lead_at, place });
    }
    let height = if placed.is_empty() { 0.0 } else { at.y + MARK_HEIGHT };
    return (placed, height);
}

/// The marks of the first line, and how many are left out for that. The last ones of the line
/// give way to the word that says so.
fn first_line<'a, 'm>(placed: Vec<PlacedMark<'a, 'm>>, width: f32) -> (Vec<PlacedMark<'a, 'm>>, usize)
{
    let all = placed.len();
    if placed.iter().all(|mark| return mark.place.top() <= 0.0)
    {
        return (placed, 0);
    }
    let fits = |(index, mark): (usize, &PlacedMark<'_, '_>)| return mark.place.top() <= 0.0 && (index == 0 || mark.place.right() + REST_ROOM <= width);
    let kept = placed.iter().enumerate().take_while(|(index, mark)| return fits((*index, mark))).count();
    let mut placed = placed;
    placed.truncate(kept);
    return (placed, all.saturating_sub(kept));
}

impl PlacedMark<'_, '_>
{
    /// Draw it from `origin` on. Returns what a click on it asks for, and whether the
    /// pointer is on it.
    fn show(self, ui: &egui::Ui, origin: egui::Pos2, id: egui::Id, checklist: &Checklist) -> (Option<ChecklistAction>, bool)
    {
        let mut is_pointed = false;
        let colors = colors(ui);
        let moved = |at: egui::Pos2| return pos2(origin.x + at.x, origin.y + at.y);
        let place = Rect::from_min_size(moved(self.place.min), self.place.size());
        let is_link = matches!(self.mark, Mark::Items { .. });
        let sense = if is_link { egui::Sense::click() } else { egui::Sense::hover() };
        let response = ui.interact(place, id, sense);
        let (words, count) = self.mark.words();
        response.widget_info(|| {
            let count = count.map(|count| return format!(" {count}")).unwrap_or_default();
            return egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{}: {words}{count}", self.mark.lead()));
        });
        let painter = ui.painter();
        if let Some(lead) = self.lead
        {
            let at = moved(self.lead_at);
            let word = Rect::from_min_size(pos2(at.x, at.y - lead.size().y / 2.0), lead.size());
            painter.galley(word.min, lead, colors.faint);
            is_pointed = ui.interact(word, id.with("lead"), egui::Sense::hover()).explained(self.mark.hint()).hovered();
        }
        let warns = matches!(self.mark, Mark::Items { is_end: true, .. });
        let edge = if warns { theme::mixed(colors.line, colors.warning, 0.6) } else { colors.line };
        let fill = if is_link && (response.hovered() || response.has_focus()) { colors.hovered } else { colors.surface };
        painter.rect(place, CornerRadius::same(theme::CONTROL_CORNER), fill, Stroke::new(1.0_f32, edge), egui::StrokeKind::Inside);
        let tile = Rect::from_center_size(pos2(place.left() + 7.0 + MARK_TILE / 2.0, place.center().y), Vec2::splat(MARK_TILE));
        match self.mark
        {
            Mark::Person(_) => Icon::Person.paint(painter, tile.center(), MARK_TILE, colors.accent),
            Mark::Items { items, .. } =>
            {
                if let Some(sign) = items.first().and_then(|first| return sign_of_category(checklist, first, items.len()))
                {
                    paint_sign(ui, tile, &sign);
                }
            }
        }
        let words_at = pos2(tile.right() + 6.0, place.center().y - self.words.size().y / 2.0);
        let words_end = words_at.x + self.words.size().x;
        painter.galley(words_at, self.words, colors.text);
        if let Some(count) = self.count
        {
            let height = count.size().y;
            painter.galley(pos2(words_end + 6.0, place.center().y - height / 2.0), count, colors.muted);
        }
        let response = response.explained(self.mark.said());
        let asked = if response.clicked() { self.mark.asked(checklist) } else { None };
        return (asked, is_pointed || response.hovered());
    }
}

/// The sign of the item where there is one, and else that of its category.
fn sign_of_category<'c>(checklist: &'c Checklist, item: &StoryItem, count: usize) -> Option<GroupSign<'c>>
{
    if count == 1
    {
        return sign_of_item(checklist, &item.category_id, &item.id, When::Now);
    }
    let index = checklist.data.progress.categories.iter().position(|category| return category.id == item.category_id)?;
    return Some(GroupSign::Category(look_of(checklist, index, &item.category_id), When::Now));
}

/// A stop on the rail.
struct Stop
{
    y: f32,
    kind: StopKind,
}

#[derive(Clone, Copy, PartialEq)]
enum StopKind
{
    /// A part with its number, and whether nothing is left of it at all.
    Part { state: PartState, number: usize, is_complete: bool },
    Mission
    {
        when: When,
        changes_something: bool,
    },
    Run(When),
}

impl StopKind
{
    fn is_passed(self) -> bool
    {
        return match self
        {
            // The road leads through a part that is being played.
            Self::Part { state, .. } => state != PartState::Later,
            Self::Mission { when, .. } | Self::Run(when) => when == When::Done,
        };
    }

    /// What its colour and its shape mean, and how this one stands.
    fn said(self) -> Said<'static>
    {
        return match self
        {
            Self::Part { state, number, is_complete } =>
            {
                let stands = match state
                {
                    PartState::Done if is_complete => "Its missions are done, and nothing else is left in it.",
                    PartState::Done => "Its missions are over, but other things are left to do in it.",
                    PartState::Current => "The story is in this part now.",
                    PartState::Later => "The story has not come to this part yet.",
                };
                hints::story::STOP_PART.named(format!("Part {number} of the story")).now(stands)
            }
            Self::Mission { when, changes_something } => hints::story::STOP_MISSION.now(match when
            {
                When::Done => "This mission is done.",
                When::Now => "This mission can be played now.",
                When::Missed => "This mission can no longer be played in this save.",
                When::Later if changes_something => "This mission comes later, and something opens or ends with it.",
                When::Later => "This mission comes later.",
                When::Unsaid => "The save does not tell how this mission stands.",
            }),
            Self::Run(when) => hints::story::STOP_RUN.now(if when == When::Done { "These missions are done." } else { "These missions come later." }),
        };
    }

    fn paint(self, ui: &egui::Ui, at: egui::Pos2)
    {
        let (painter, colors) = (ui.painter(), colors(ui));
        match self
        {
            Self::Part { state, number, is_complete } =>
            {
                let (fill, edge, ink) = match state
                {
                    PartState::Done if is_complete => (colors.done, colors.done, colors.window),
                    // The missions are played, and other things are left there: no tick yet.
                    PartState::Done => (colors.window, colors.done, theme::ink(ui, colors.done)),
                    PartState::Current => (colors.accent, colors.accent, colors.on_accent),
                    PartState::Later => (colors.surface, colors.faint, colors.muted),
                };
                painter.circle(at, PART_NODE, fill, Stroke::new(if fill == edge { 1.5_f32 } else { 2.0 }, edge));
                if is_complete
                {
                    Icon::Check.paint(painter, at, PART_NODE * 1.2, ink);
                }
                else
                {
                    painter.text(at, Align2::CENTER_CENTER, number, theme::strong_font(ui.style(), theme::SMALL_SIZE), ink);
                }
            }
            Self::Mission { when: When::Now, .. } =>
            {
                painter.circle(at, 8.0, colors.window, Stroke::new(2.0_f32, colors.accent));
                painter.circle_filled(at, 4.0, colors.accent);
            }
            Self::Mission { when: When::Done, .. } | Self::Run(When::Done) =>
            {
                painter.circle_filled(at, 5.0, colors.done);
            }
            Self::Mission { when: When::Missed, .. } =>
            {
                painter.circle_filled(at, 5.0, missed_color());
            }
            Self::Mission { changes_something, .. } =>
            {
                let (radius, ink) = if changes_something { (5.5, colors.muted) } else { (4.0, colors.faint) };
                painter.circle(at, radius, colors.window, Stroke::new(1.5_f32, ink));
            }
            Self::Run(_) =>
            {
                painter.circle_filled(at, 6.0, colors.window);
                for shift in [-5.0, 0.0, 5.0]
                {
                    painter.circle_filled(pos2(at.x, at.y + shift), 1.7, colors.faint);
                }
            }
        }
    }
}

/// The line from stop to stop, green as far as the story was played, with the stops on it.
fn paint_rail(ui: &egui::Ui, x: f32, stops: &[Stop], behind: egui::layers::ShapeIdx)
{
    let colors = colors(ui);
    let segments = stops.iter().zip(stops.iter().skip(1)).map(|(from, to)| {
        let is_passed = from.kind.is_passed() && (to.kind.is_passed() || matches!(to.kind, StopKind::Mission { when: When::Now, .. }));
        let line = if is_passed { Stroke::new(3.0_f32, colors.done) } else { Stroke::new(2.0_f32, colors.line) };
        return Shape::line_segment([pos2(x, from.y), pos2(x, to.y)], line);
    });
    ui.painter().set(behind, Shape::Vec(segments.collect()));
    let seen = ui.clip_rect().y_range().expand(PART_NODE * 2.0);
    for (index, stop) in stops.iter().enumerate().filter(|(_, stop)| return seen.contains(stop.y))
    {
        let at = pos2(x, stop.y);
        stop.kind.paint(ui, at);
        let area = Rect::from_center_size(at, Vec2::splat(PART_NODE * 2.0));
        ui.interact(area, ui.id().with(("story-stop", index)), egui::Sense::hover()).explained(stop.kind.said());
    }
}

/// When a mission can be played, for the end of its row.
fn end_of_row(story: &StoryStanding, mission: &StoryItem, when: When, colors: &Colors) -> Option<(String, Color32)>
{
    // Of two only one can be the next one, and which one is up to the player.
    let is_only = || {
        let missions = story.road().flat_map(|(_, milestones)| return milestones);
        return missions.filter(|milestone| return when_played(story, &milestone.mission) == When::Now).nth(1).is_none();
    };
    let away = |missions: usize| {
        return match missions
        {
            0 => "later".to_string(),
            1 => "1 mission away".to_string(),
            count => format!("{count} missions away"),
        };
    };
    return match (when, story.of(&mission.category_id, &mission.id).map(|standing| return &standing.availability))
    {
        (When::Now, _) => Some((if is_only() { "Play next" } else { "Can play now" }.to_string(), colors.accent)),
        (When::Missed, _) => Some(("missed".to_string(), missed_color())),
        (When::Later, Some(Availability::Later(waiting))) => Some((away(waiting.missions), colors.muted)),
        _ => None,
    };
}

/// One mission with who gives it, what it is worth and what it changes.
fn mission_row(ui: &mut egui::Ui, checklist: &Checklist, story: &StoryStanding, (milestone, when): (&Milestone, When)) -> Option<ChecklistAction>
{
    let mission = &milestone.mission;
    let marks = marks_of(milestone);
    let width = ui.available_width();
    let is_beside = width >= BESIDE;
    let marks_from = if is_beside { width * MARKS_FROM } else { TILE + 18.0 };
    let marks_room = width - marks_from - if is_beside { END_ROOM } else { 10.0 };
    let (placed, marks_height) = place_marks(ui, &marks, marks_room);
    // A mission that opens a lot does not push the next ones out of sight.
    let whole = egui::Id::new(("story-marks", mission.category_id.as_str(), mission.id.as_str()));
    let is_whole = ui.data(|data| return data.get_temp::<bool>(whole)).unwrap_or_default();
    let (placed, rest) = if is_whole { (placed, 0) } else { first_line(placed, marks_room) };
    let marks_height = if rest > 0 { MARK_HEIGHT } else { marks_height };
    let height = match (placed.is_empty(), is_beside)
    {
        (true, _) => ROW_HEIGHT,
        (false, true) => (marks_height + 12.0).max(ROW_HEIGHT),
        (false, false) => ROW_HEIGHT + marks_height + 6.0,
    };
    let (cell, response) = ui.allocate_exact_size(vec2(width, height), egui::Sense::click());
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &mission.name));
    if !ui.is_rect_visible(cell)
    {
        return None;
    }
    let ink = colors(ui);
    let is_near = response.hovered() || response.has_focus();
    let corners = CornerRadius::same(theme::CONTROL_CORNER);
    if when == When::Now
    {
        let edge = Stroke::new(1.0_f32, theme::mixed(ink.line, ink.accent, 0.45));
        ui.painter().rect(cell, corners, theme::mixed(ink.window, ink.accent, if is_near { 0.2 } else { 0.12 }), edge, egui::StrokeKind::Inside);
    }
    else if is_near
    {
        ui.painter().rect_filled(cell, corners, ink.hovered);
    }
    // The name stays at the first row of the marks.
    let middle = cell.top() + ROW_HEIGHT / 2.0;
    let tile = Rect::from_center_size(pos2(cell.left() + 8.0 + TILE / 2.0, middle), Vec2::splat(TILE));
    if let Some(sign) = sign_of_item(checklist, &mission.category_id, &mission.id, when)
    {
        paint_sign(ui, tile, &sign);
    }
    let end = end_of_row(story, mission, when, ink);
    let has_marks_beside = is_beside && !placed.is_empty();
    let right = if has_marks_beside { cell.left() + marks_from - 14.0 } else { cell.right() - if end.is_some() { END_ROOM } else { 34.0 } };
    write_name(ui, checklist, story, (mission, when), Rect::from_min_max(pos2(tile.right() + 10.0, middle), pos2(right, middle)));
    let at_end = pos2(cell.right() - 10.0, middle);
    match end
    {
        Some((text, color)) =>
        {
            let font = if when == When::Now { theme::strong_font(ui.style(), theme::SMALL_SIZE) } else { FontId::proportional(theme::SMALL_SIZE) };
            ui.painter().text(at_end, Align2::RIGHT_CENTER, text, font, theme::ink(ui, color));
        }
        None if when == When::Done => Icon::Check.paint(ui.painter(), pos2(at_end.x - 7.0, middle), 14.0, ink.done),
        None => {}
    }
    let origin = pos2(cell.left() + marks_from, if is_beside { cell.top() + 6.0 } else { cell.top() + ROW_HEIGHT });
    let row = response.id;
    let (mut asked, mut is_on_mark) = (None, false);
    if rest > 0
    {
        let after = placed.last().map_or(0.0, |mark| return mark.place.right() + 4.0);
        let word = Rect::from_min_size(pos2(origin.x + after, origin.y), vec2(REST_ROOM - 4.0, MARK_HEIGHT));
        let more = ui.interact(word, whole.with("more"), egui::Sense::click());
        more.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{rest} more")));
        let color = if more.hovered() || more.has_focus() { ink.text } else { ink.accent };
        ui.painter().text(word.center(), Align2::CENTER_CENTER, format!("+{rest}"), theme::strong_font(ui.style(), theme::SMALL_SIZE), theme::ink(ui, color));
        let more = more.on_hover_cursor(egui::CursorIcon::PointingHand).explained(hints::story::MORE_OPENS.named(format!("{rest} more")));
        if more.clicked()
        {
            ui.data_mut(|data| data.insert_temp(whole, true));
        }
        is_on_mark = more.hovered();
    }
    for (index, mark) in placed.into_iter().enumerate()
    {
        let (asks, is_pointed) = mark.show(ui, origin, row.with(index), checklist);
        (asked, is_on_mark) = (asks.or(asked), is_on_mark || is_pointed);
    }
    // A mark lies over the row and has a hint of its own: never two of them at once.
    let response = if is_on_mark { response } else { response.explained_by(|ui| about_mission(ui, checklist, story, (mission, when))) };
    return asked.or_else(|| return place_asked(&response, checklist, &mission.category_id, &mission.id));
}

/// The card of a mission: when it can be played, what it needs, who gives it, and what a
/// click does.
fn about_mission(ui: &mut egui::Ui, checklist: &Checklist, story: &StoryStanding, (mission, when): (&StoryItem, When))
{
    let standing = story.of(&mission.category_id, &mission.id);
    title_of_card(ui, &mission.name);
    facts_of_item(ui, standing, checklist.gains.of_item(&mission.category_id, &mission.id));
    let ink = colors(ui).text;
    if let Some(giver) = story.giver_of(&mission.category_id, &mission.id)
    {
        row(ui, "Given by", |ui| value(ui, giver, ink));
    }
    let stands = match when
    {
        When::Done => "Done in this save",
        When::Now => "Can be played now",
        When::Missed => "Can no longer be played in this save",
        When::Later => "Comes later in the story",
        When::Unsaid => "The save does not tell how it stands",
    };
    row(ui, "Mission", |ui| value(ui, stands, ink));
    if checklist.mapped.contains(&mission.category_id)
    {
        hint_below(ui, &hints::story::ROAD_MISSION);
    }
}

/// The name of a mission, and behind it who gives it and what it adds to the game's own
/// percentage, as far as there is room.
fn write_name(ui: &egui::Ui, checklist: &Checklist, story: &StoryStanding, (mission, when): (&StoryItem, When), line: Rect)
{
    let ink = colors(ui);
    let small = FontId::proportional(theme::SMALL_SIZE);
    let font = if when == When::Now { theme::strong_font(ui.style(), theme::BODY_SIZE) } else { FontId::proportional(theme::BODY_SIZE) };
    let color = if when == When::Done { ink.muted } else { ink.text };
    let name = cut(ui, &mission.name, font, color, line.width());
    let mut end = line.left() + name.size().x;
    ui.painter().galley(pos2(line.left(), line.center().y - name.size().y / 2.0), name, color);
    let gain = checklist.gains.of_item(&mission.category_id, &mission.id).filter(|gain| return gain.items == 1);
    let worth = gain.and_then(|gain| return worth_in_figures(gain.percent)).filter(|_| return when != When::Done);
    // Some games put the giver before the name of the mission.
    let giver = story.giver_of(&mission.category_id, &mission.id).filter(|giver| return !mission.name.starts_with(*giver));
    let giver = giver.map(str::to_string);
    for (text, color) in [(giver, ink.muted), (worth, ink.muted)].into_iter().filter_map(|(text, color)| return Some((text?, color)))
    {
        let text = ui.painter().layout_no_wrap(text, small.clone(), color);
        if end + 10.0 + text.size().x > line.right()
        {
            break;
        }
        let at = pos2(end + 10.0, line.center().y - text.size().y / 2.0 + 1.0);
        end = at.x + text.size().x;
        ui.painter().galley(at, text, color);
    }
}

/// The line that stands for several missions. Returns whether it was clicked.
fn run_row(ui: &mut egui::Ui, missions: &[Milestone], when: When, is_open: bool) -> bool
{
    let (cell, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), egui::Sense::click());
    let told = format!("{} missions{}", missions.len(), if when == When::Done { " done" } else { "" });
    response.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::CollapsingHeader, true, is_open, &told));
    if !ui.is_rect_visible(cell)
    {
        return response.clicked();
    }
    let hint = if when == When::Done { &hints::story::RUN_DONE } else { &hints::story::RUN_LATER };
    let names = first_names(missions.iter().map(|milestone| return milestone.mission.name.as_str()));
    let response = response.explained(hint.named(told.as_str()).now(format!("{names}.")));
    let (painter, colors) = (ui.painter(), colors(ui));
    if response.hovered() || response.has_focus()
    {
        painter.rect_filled(cell, CornerRadius::same(theme::CONTROL_CORNER), colors.hovered);
    }
    let middle = cell.center().y;
    let openness = ui.ctx().animate_bool(response.id.with("open"), is_open);
    super::super::cards::paint_flip_mark(painter, pos2(cell.left() + 8.0 + TILE / 2.0, middle), openness, colors.muted);
    let ink = if when == When::Done { colors.done } else { colors.muted };
    let count = painter.text(pos2(cell.left() + TILE + 18.0, middle), Align2::LEFT_CENTER, told, FontId::proportional(theme::BODY_SIZE), ink);
    if !is_open
    {
        let names: Vec<&str> = missions.iter().map(|milestone| return milestone.mission.name.as_str()).collect();
        let names = cut(ui, &names.join(", "), FontId::proportional(theme::SMALL_SIZE), colors.faint, cell.right() - count.right() - 24.0);
        let height = names.size().y;
        painter.galley(pos2(count.right() + 12.0, middle - height / 2.0 + 1.0), names, colors.faint);
    }
    return response.clicked();
}

impl ManagerWindow
{
    /// The story from its first part to the last. `groups` are the cards of its parts.
    pub(super) fn story_road(&self, ui: &mut egui::Ui, checklist: &Checklist, groups: &[ItemGroup], maps: &mut ListMaps<'_>) -> Option<ChecklistAction>
    {
        let story = checklist.report.story.as_ref()?;
        let mut action = None;
        let mut stops: Vec<Stop> = Vec::new();
        let mut is_next_sought = self.completion.just_opened.as_deref() == Some(NEXT_MISSION);
        let whole = ui.available_rect_before_wrap();
        let behind = ui.painter().add(Shape::Noop);
        let beside_rail = Rect::from_min_max(pos2(whole.left() + RAIL_ROOM, whole.top()), whole.max);
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(beside_rail), |ui| {
            let row = CardRow { columns: 1, width: ui.available_width(), order: self.completion.order, is_extra_told: false, is_low: false, is_opening_told: false };
            let mut card = |ui: &mut egui::Ui, group: &ItemGroup| {
                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing.y = CARD_GAP;
                    action = self.card_rows(ui, checklist, &[group], row, maps).or(action.take());
                });
            };
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut clicked = None;
            for (index, (part, missions)) in story.road().enumerate()
            {
                if index > 0
                {
                    ui.add_space(PART_GAP);
                }
                let group = groups.iter().find(|group| return group.key == story_key(&part.id));
                // A part without a card has nothing in the list that is left.
                let is_complete = part.state == PartState::Done && group.is_none_or(|group| return group.done >= group.total);
                stops.push(Stop { y: ui.cursor().top() + CARD_HEIGHT / 2.0, kind: StopKind::Part { state: part.state, number: index.saturating_add(1), is_complete } });
                if let Some(group) = group
                {
                    card(ui, group);
                }
                ui.add_space(MARK_GAP);
                let is_open = |key: &str| return self.completion.expanded.contains(key);
                for line in lines(missions, |milestone| return when_played(story, &milestone.mission), is_open)
                {
                    let y = ui.cursor().top() + ROW_HEIGHT / 2.0;
                    match line
                    {
                        Line::Mission(milestone, when) =>
                        {
                            stops.push(Stop { y, kind: StopKind::Mission { when, changes_something: milestone.changes_something() } });
                            clicked = mission_row(ui, checklist, story, (milestone, when)).or(clicked.take());
                            if is_next_sought && (when == When::Now || story.next_mission.as_ref() == Some(&milestone.mission))
                            {
                                let row = Rect::from_min_size(pos2(ui.min_rect().left(), y), vec2(0.0, 0.0));
                                ui.scroll_to_rect(row, Some(egui::Align::Center));
                                is_next_sought = false;
                            }
                        }
                        Line::Run { key, missions, when, is_open } =>
                        {
                            stops.push(Stop { y, kind: StopKind::Run(when) });
                            if run_row(ui, missions, when, is_open)
                            {
                                clicked = Some(ChecklistAction::Toggle(key));
                            }
                        }
                    }
                }
            }
            // What the package puts into no part of the story.
            for group in groups.iter().filter(|group| return group.key == story_key("") && !group.items.is_empty())
            {
                ui.add_space(PART_GAP);
                card(ui, group);
            }
            action = clicked.or(action.take());
        });
        paint_rail(ui, whole.left() + RAIL, &stops, behind);
        return action;
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn item(category: &str, id: &str) -> StoryItem
    {
        return StoryItem { category_id: category.to_string(), id: id.to_string(), category: category.to_uppercase(), name: id.to_string() };
    }

    fn mission(id: &str, opens: Vec<StoryItem>) -> Milestone
    {
        return Milestone { mission: item("missions", id), leads_to: Vec::new(), opens, people: Vec::new(), ends: Vec::new() };
    }

    /// `d` is done, `n` can be played now, and everything else comes later.
    fn when(milestone: &Milestone) -> When
    {
        return match milestone.mission.id.chars().next()
        {
            Some('d') => When::Done,
            Some('n') => When::Now,
            _ => When::Later,
        };
    }

    fn told(missions: &[Milestone], open: &[&str]) -> Vec<String>
    {
        return lines(missions, when, |key| return open.contains(&key))
            .into_iter()
            .map(|line| match line
            {
                Line::Mission(milestone, _) => return milestone.mission.id.clone(),
                Line::Run { missions, is_open, .. } => return format!("{}{}", missions.len(), if is_open { " open" } else { "" }),
            })
            .collect();
    }

    #[test]
    fn missions_that_are_done_or_change_nothing_are_folded_away_and_the_others_are_not()
    {
        let quiet = |id: &str| return mission(id, Vec::new());
        let road: Vec<Milestone> = ["d1", "d2", "d3", "n1", "a", "b", "c"].into_iter().map(quiet).collect();
        assert_eq!(told(&road, &[]), ["3", "n1", "3"]);
        assert_eq!(told(&road, &["story-run:missions/a"]), ["3", "n1", "3 open", "a", "b", "c"]);
        let with_change = [quiet("a"), quiet("b"), mission("gate", vec![item("tags", "one")]), quiet("c")];
        assert_eq!(told(&with_change, &[]), ["a", "b", "gate", "c"], "two are not worth a line of their own");
    }

    #[test]
    fn what_a_mission_changes_is_told_by_category_and_what_it_ends_first()
    {
        let mut gate = mission("gate", vec![item("tags", "one"), item("shops", "bakery"), item("tags", "two")]);
        gate.ends = vec![item("dates", "Ann")];
        gate.people = vec!["Tom".to_string()];
        // The same place in a second list.
        gate.opens.push(item("trophies", "bakery"));
        let words: Vec<String> = marks_of(&gate).iter().map(|mark| return format!("{} {:?}", mark.lead(), mark.words())).collect();
        assert_eq!(words, ["Last chance (\"Ann\", None)", "New (\"Tom\", None)", "Opens (\"TAGS\", Some(2))", "Opens (\"bakery\", None)"]);
    }

    #[test]
    fn marks_go_on_below_where_the_row_is_full_and_none_is_wider_than_its_room()
    {
        let gate = mission("gate", ["a long name for a place", "b", "c", "d"].into_iter().map(|name| return item(name, name)).collect());
        let marks = marks_of(&gate);
        let context = egui::Context::default();
        let _ = context.run(egui::RawInput::default(), |context| {
            egui::CentralPanel::default().show(context, |ui| {
                let (one_row, low) = place_marks(ui, &marks, 2000.0);
                assert!(one_row.iter().all(|mark| return mark.place.top() == 0.0) && low == MARK_HEIGHT);
                let (rows, high) = place_marks(ui, &marks, 130.0);
                assert!(high > MARK_HEIGHT, "{high}");
                assert_eq!(rows.iter().filter(|mark| return mark.lead.is_some()).count(), 1, "the word is told once");
                for (one, next) in rows.iter().zip(rows.iter().skip(1))
                {
                    assert!(next.place.top() > one.place.top() || next.place.left() > one.place.right(), "they do not lie on each other");
                }
                assert_eq!(place_marks(ui, &[], 130.0).1, 0.0);
                let (kept, rest) = first_line(rows, 130.0);
                assert!(rest > 0 && kept.len() + rest == marks.len() && kept.iter().all(|mark| return mark.place.top() == 0.0), "{} and {rest}", kept.len());
                assert_eq!(first_line(one_row, 2000.0).1, 0, "all of them have room");
            });
        });
    }
}
