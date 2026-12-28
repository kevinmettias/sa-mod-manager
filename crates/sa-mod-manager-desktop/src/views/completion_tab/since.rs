//! What the player did since the save before, over the checklist.

use eframe::egui::{self, Color32};
use super::{ChecklistAction, look_of};
use super::group_cards::GroupSign;
use super::item_row::{ItemRow, about_item, place_asked, sign_of_item, small_font};
use super::sections::When;
use super::story_card::item_link;
use super::super::cards::{card, heading};
use super::super::compact_text::Piece;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::local_datetime;
use super::super::moments::ago;
use super::super::page_parts::{LongList, picker};
use super::super::super::theme::{self, colors};
use super::super::super::window::{Checklist, SinceBefore, SincePanelState};
use crate::capabilities::progress::{ChangedItem, MovedItem, StoryItem};
use crate::workspace::{SaveHistory, SavePlace};

/// How many saves can be chosen here.
const LISTED_SAVES: usize = 40;

const PICKER_WIDTH: f32 = 108.0;

/// So many categories are shown before somebody asks for the others.
const FIRST_GROUPS: usize = 5;

/// So many items that are further along are shown before somebody asks for the others.
const FIRST_MOVED: usize = 6;

/// So many names of one category.
const FIRST_NAMES: usize = 12;

/// What became of the items of a list.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Turned
{
    Done,
    Undone,
    /// It can be done now and could not before.
    Opened,
}

impl Turned
{
    fn key(self) -> &'static str
    {
        return match self
        {
            Self::Done => "done",
            Self::Undone => "undone",
            Self::Opened => "opened",
        };
    }

    /// The words over the list. What was done comes first and needs none.
    fn title(self) -> Option<&'static str>
    {
        return match self
        {
            Self::Done => None,
            Self::Undone => Some("No longer done"),
            Self::Opened => Some("Can be done now and could not before"),
        };
    }

    fn color(self, ui: &egui::Ui) -> Color32
    {
        let colors = colors(ui);
        return match self
        {
            Self::Done => colors.done,
            Self::Undone => colors.warning,
            Self::Opened => colors.accent,
        };
    }

    fn figure(self, count: usize) -> String
    {
        return match self
        {
            Self::Done => format!("+{count}"),
            Self::Undone => format!("−{count}"),
            Self::Opened => count.to_string(),
        };
    }
}

/// The items of one category to which the same happened.
pub(super) struct Group<'a>
{
    pub(super) category_id: &'a str,
    pub(super) category: &'a str,
    /// The id and the name of each.
    pub(super) items: Vec<(&'a str, &'a str)>,
}

/// The items by their category, each where its first item is.
fn by_category<'a>(items: impl Iterator<Item = (&'a str, &'a str, &'a str, &'a str)>) -> Vec<Group<'a>>
{
    let mut groups: Vec<Group<'a>> = Vec::new();
    for (category_id, category, id, name) in items
    {
        match groups.iter_mut().find(|group| return group.category_id == category_id)
        {
            Some(group) => group.items.push((id, name)),
            None => groups.push(Group { category_id, category, items: vec![(id, name)] }),
        }
    }
    return groups;
}

pub(super) fn turned(items: &[ChangedItem], is_done: bool) -> Vec<Group<'_>>
{
    let items = items.iter().filter(|item| return item.is_done == is_done);
    return by_category(items.map(|item| return (item.category_id.as_str(), item.category.as_str(), item.id.as_str(), item.name.as_str())));
}

fn opened(items: &[StoryItem]) -> Vec<Group<'_>>
{
    return by_category(items.iter().map(|item| return (item.category_id.as_str(), item.category.as_str(), item.id.as_str(), item.name.as_str())));
}

/// The names in one line, each once: of `Oyster Bay (oyster 4)` and `Oyster Bay
/// (oyster 9)` the place is enough, for the row says how many there are.
pub(super) fn in_short(names: &[(&str, &str)]) -> String
{
    let mut places: Vec<&str> = Vec::new();
    for (_, name) in names
    {
        let place = name.strip_suffix(')').and_then(|name| return name.rsplit_once(" (")).map_or(*name, |(place, _)| return place);
        if !places.contains(&place)
        {
            places.push(place);
        }
    }
    return places.join(", ");
}

fn wish_to_see() -> egui::Id
{
    return egui::Id::new("show_what_changed");
}

/// `+14 with this save`, when it has more than the one before it. A click makes the
/// page of the checklist scroll to what was done, and is told.
pub(super) fn gained_line(ui: &mut egui::Ui, state: &SincePanelState) -> bool
{
    let Some(gained) = gained(state) else
    {
        return false;
    };
    let words = if state.chosen().is_none() { "with this save" } else { "since the chosen save" };
    let text = theme::strong(ui, format!("{} {words}", Turned::Done.figure(gained)), theme::SMALL_SIZE).color(Turned::Done.color(ui));
    let line = ui.add(egui::Label::new(text).selectable(false).sense(egui::Sense::click()));
    let is_clicked = line.on_hover_text("See what was done").on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
    if is_clicked
    {
        ui.data_mut(|data| data.insert_temp(wish_to_see(), true));
        ui.ctx().request_repaint();
    }
    return is_clicked;
}

/// How many items the shown save has more than the one before it. Nothing while
/// it is compared with a later one, or gained nothing.
fn gained(state: &SincePanelState) -> Option<usize>
{
    let shown = state.shown.as_ref().filter(|shown| return !shown.is_later)?;
    return Some(shown.items.iter().filter(|item| return item.is_done).count()).filter(|gained| return *gained > 0);
}

/// What was done between the shown save and another one the player had.
pub(super) fn since_card(
    ui: &mut egui::Ui,
    checklist: &Checklist,
    state: &mut SincePanelState,
    history: Option<&SaveHistory>,
) -> Option<ChecklistAction>
{
    if state.shown.is_none() && state.error.is_none()
    {
        return None;
    }
    let from = ui.next_widget_position();
    let action = card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.horizontal(|ui| {
            heading(ui, Icon::Clock, "What changed");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| other_save(ui, state, history));
        });
        if let Some(error) = &state.error
        {
            ui.weak(format!("The save before could not be compared: {error}"));
        }
        let shown = state.shown.as_ref()?;
        let mut action = figures(ui, checklist, shown);
        for (turn, groups) in [
            (Turned::Done, turned(&shown.items, true)),
            (Turned::Undone, turned(&shown.items, false)),
            (Turned::Opened, opened(&shown.opened)),
        ]
        {
            if turn == Turned::Opened
            {
                action = moved_rows(ui, checklist, &shown.moved).or(action);
            }
            action = group_rows(ui, checklist, turn, &groups).or(action);
        }
        return action;
    });
    if ui.data_mut(|data| return data.remove_temp::<bool>(wish_to_see())).is_some()
    {
        let to = ui.next_widget_position();
        ui.scroll_to_rect(egui::Rect::from_two_pos(from, to), Some(egui::Align::TOP));
    }
    return action;
}

/// The save it is compared with, at the end of the first line.
fn other_save(ui: &mut egui::Ui, state: &mut SincePanelState, history: Option<&SaveHistory>)
{
    let Some((written_unix, is_later)) = state.shown.as_ref().map(|shown| return (shown.written_unix, shown.is_later)) else
    {
        return;
    };
    match history
    {
        Some(history) => other_saves(ui, state, history, written_unix),
        None =>
        {
            ui.label(ago(written_unix)).on_hover_text(local_datetime(written_unix));
        }
    }
    // The heading before it needs its room more than this word does.
    let word = if is_later { "until" } else { "since" };
    let wide = ui.painter().layout_no_wrap(word.to_string(), egui::FontId::proportional(theme::SMALL_SIZE), egui::Color32::WHITE).size().x;
    if wide + ui.spacing().item_spacing.x <= ui.available_width()
    {
        ui.label(theme::muted(ui, word));
    }
}

/// How much changed, in one line, and the way to see it on the map.
fn figures(ui: &mut egui::Ui, checklist: &Checklist, shown: &SinceBefore) -> Option<ChecklistAction>
{
    let mut action = None;
    let done = shown.items.iter().filter(|item| return item.is_done).count();
    let counts = [(Turned::Done, done, "done"), (Turned::Undone, shown.items.len().saturating_sub(done), "no longer done")];
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        if shown.items.is_empty()
        {
            let words = if shown.moved.is_empty() { "Nothing on the checklist changed" } else { "Nothing new is done" };
            ui.label(theme::muted(ui, words));
        }
        for (turn, count, words) in counts.into_iter().filter(|(_, count, _)| return *count > 0)
        {
            let text = theme::strong(ui, format!("{} {words}", turn.figure(count)), theme::BODY_SIZE);
            ui.label(text.color(turn.color(ui)));
        }
        if let Some((then, now)) = shown.game_percent.as_ref().filter(|(then, now)| return then != now)
        {
            ui.label(theme::muted(ui, format!("{then}% → {now}%"))).on_hover_text("The game's own percentage, before and after");
        }
        let changed = shown.items.iter().filter(|item| return item.is_done).map(|item| return &item.category_id);
        let further = shown.moved.iter().filter(|item| return item.has_more()).map(|item| return &item.category_id);
        let mut changed = changed.chain(further).chain(shown.opened.iter().map(|item| return &item.category_id));
        if !shown.is_later
            && changed.any(|category| return checklist.mapped.contains(category))
            && labeled_button(ui, Icon::Map, "Show on the map", Weight::Plain).on_hover_text("Mark all of it on the map").clicked()
        {
            action = Some(ChecklistAction::ShowChangesOnMap);
        }
    });
    return action;
}

/// The items that are further along without being done, or less far, each with how much
/// of it there was and is.
fn moved_rows(ui: &mut egui::Ui, checklist: &Checklist, moved: &[MovedItem]) -> Option<ChecklistAction>
{
    if moved.is_empty()
    {
        return None;
    }
    ui.add_space(6.0);
    let title = if moved.iter().all(MovedItem::has_more) { "Further along" } else { "Further along, or less far" };
    ui.label(theme::muted(ui, title));
    let list = LongList::new(ui, "moved", [moved.len(), FIRST_MOVED]);
    let mut action = None;
    for item in moved.iter().take(list.shown(ui))
    {
        let standing = checklist.report.story.as_ref().and_then(|story| return story.of(&item.category_id, &item.id));
        let row = ItemRow {
            sign: sign_of_item(checklist, &item.category_id, &item.id, When::Now),
            name: &item.name,
            person: None,
            below: vec![Piece::new(&item.category, &small_font(), colors(ui).muted)],
            end: item.in_words(),
            end_color: if item.has_more() { colors(ui).accent } else { colors(ui).warning },
            is_open: None,
        };
        let worth = checklist.gains.of_item(&item.category_id, &item.id);
        let row = row.show(ui).on_hover_ui(|ui| about_item(ui, &item.name, standing, worth));
        action = place_asked(&row, checklist, &item.category_id, &item.id).or(action);
    }
    list.more_button(ui);
    return action;
}

/// The items to which the same happened: a line for each category.
fn group_rows(ui: &mut egui::Ui, checklist: &Checklist, turn: Turned, groups: &[Group<'_>]) -> Option<ChecklistAction>
{
    if groups.is_empty()
    {
        return None;
    }
    if let Some(title) = turn.title()
    {
        ui.add_space(6.0);
        ui.label(theme::muted(ui, title));
    }
    let list = LongList::new(ui, turn.key(), [groups.len(), FIRST_GROUPS]);
    let mut action = None;
    for group in groups.iter().take(list.shown(ui))
    {
        action = match group.items.as_slice()
        {
            [(id, name)] => item_line(ui, checklist, turn, group, (id, name)),
            _ => group_line(ui, checklist, turn, group),
        }
        .or(action);
    }
    list.more_button(ui);
    return action;
}

/// The line of a category of which only this item changed.
fn item_line(ui: &mut egui::Ui, checklist: &Checklist, turn: Turned, group: &Group<'_>, (id, name): (&str, &str)) -> Option<ChecklistAction>
{
    let story = checklist.report.story.as_ref();
    let row = ItemRow {
        sign: sign_of_item(checklist, group.category_id, id, When::Now),
        name,
        person: story.and_then(|story| return story.giver_of(group.category_id, id)),
        below: vec![Piece::new(group.category, &small_font(), colors(ui).muted)],
        // One that has opened is told by the words over it.
        end: if turn == Turned::Opened { String::new() } else { turn.figure(1) },
        end_color: turn.color(ui),
        is_open: None,
    };
    let standing = story.and_then(|story| return story.of(group.category_id, id));
    let worth = checklist.gains.of_item(group.category_id, id);
    let row = row.show(ui).on_hover_ui(|ui| about_item(ui, name, standing, worth));
    return place_asked(&row, checklist, group.category_id, id);
}

/// The line of a category of which several items changed. It opens to their names.
fn group_line(ui: &mut egui::Ui, checklist: &Checklist, turn: Turned, group: &Group<'_>) -> Option<ChecklistAction>
{
    let index = checklist.data.progress.categories.iter().position(|category| return category.id == group.category_id);
    let row = ItemRow {
        sign: index.map(|index| return GroupSign::Category(look_of(checklist, index, group.category_id), When::Now)),
        name: group.category,
        person: None,
        below: vec![Piece::new(in_short(&group.items), &small_font(), colors(ui).muted)],
        end: turn.figure(group.items.len()),
        end_color: turn.color(ui),
        is_open: None,
    };
    let mut action = None;
    row.show_fold(ui, ("since_group", turn.key(), group.category_id), |ui| {
        let list = LongList::new(ui, group.category_id, [group.items.len(), FIRST_NAMES]);
        for (id, name) in group.items.iter().take(list.shown(ui))
        {
            let [category_id, id, category, name] = [group.category_id, id, group.category, name].map(str::to_string);
            action = item_link(ui, checklist, &StoryItem { category_id, id, category, name }, None).or(action.take());
        }
        list.more_button(ui);
    });
    return action;
}

/// The other save to compare with.
fn other_saves(ui: &mut egui::Ui, state: &mut SincePanelState, history: &SaveHistory, shown_unix: u64)
{
    let mut choice: Option<Option<SavePlace>> = None;
    let picker = picker("since_save").width(PICKER_WIDTH).selected_text(ago(shown_unix)).show_ui(ui, |ui| {
        if ui.selectable_label(state.chosen().is_none(), "The save before").clicked()
        {
            choice = Some(None);
        }
        // A save that several revisions hold is one save.
        for save in history.saves().iter().rev().take(LISTED_SAVES)
        {
            let text = format!("{}   {}", local_datetime(save.written_unix), save.place.file_name());
            if ui.selectable_label(state.chosen() == Some(&save.place), text).clicked()
            {
                choice = Some(Some(save.place.clone()));
            }
        }
    });
    picker.response.on_hover_text(format!("The save of {}. Choose another one to compare with", local_datetime(shown_unix)));
    if let Some(choice) = choice
    {
        state.choose(choice);
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn changed(category: &str, id: &str, is_done: bool) -> ChangedItem
    {
        let [category_id, name] = [category.to_lowercase(), format!("{category} {id}")];
        return ChangedItem { category_id, category: category.to_string(), id: id.to_string(), name, is_done };
    }

    #[test]
    fn changes_stand_together_by_category_in_the_order_they_came()
    {
        let items = [changed("Tags", "1", true), changed("Races", "4", true), changed("Tags", "2", true), changed("Tags", "9", false)];
        let done: Vec<(&str, usize)> = turned(&items, true).iter().map(|group| return (group.category, group.items.len())).collect();
        assert_eq!(done, [("Tags", 2), ("Races", 1)]);
        let undone = turned(&items, false);
        assert_eq!(undone.len(), 1, "what is no longer done stands by itself");
        assert_eq!(undone.first().map(|group| return group.items.as_slice()), Some([("9", "Tags 9")].as_slice()));
    }

    #[test]
    fn a_place_with_several_items_is_named_once()
    {
        let names = [("1", "Oyster Bay (oyster 4)"), ("2", "Oyster Bay (oyster 9)"), ("3", "The Pier"), ("4", "Hill (north) end")];
        assert_eq!(in_short(&names), "Oyster Bay, The Pier, Hill (north) end");
    }

    #[test]
    fn a_figure_says_which_way_it_went()
    {
        assert_eq!([Turned::Done, Turned::Undone, Turned::Opened].map(|turn| return turn.figure(3)), ["+3", "−3", "3"]);
    }

    #[test]
    fn a_save_gained_only_what_it_has_more_than_the_one_before()
    {
        let mut state = SincePanelState::default();
        assert_eq!(gained(&state), None);
        let items = vec![changed("Tags", "1", true), changed("Tags", "2", false)];
        let place = SavePlace::File("before.b".into());
        let shown = SinceBefore {
            save: place,
            written_unix: 1,
            is_later: false,
            items,
            moved: Vec::new(),
            opened: Vec::new(),
            game_percent: None,
        };
        state.shown = Some(shown.clone());
        assert_eq!(gained(&state), Some(1));
        state.shown = Some(SinceBefore { is_later: true, ..shown });
        assert_eq!(gained(&state), None, "a later save was not gained by this one");
    }
}
