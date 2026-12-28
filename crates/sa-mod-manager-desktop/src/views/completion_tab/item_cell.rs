//! One item in the checklist: its box, its name and what can be done with it.

use eframe::egui::{self, vec2};
use super::{ChecklistAction, ItemToMark};
use super::listing::ListedItem;
use super::item_row::{facts_of_item, has_hint};
use super::sections::{When, when_of};
use super::super::compact_text::{Piece, is_named_after, line_of_pieces};
use super::super::map_view::light_row;
use super::super::state_marks::{CategoryLook, availability_color, checklist_box};
use super::super::super::theme::{self, colors};
use crate::capabilities::progress::ItemStanding;
use crate::capabilities::world_map::MarkerState;

const ITEM_ROW_HEIGHT: f32 = 25.0;

/// The mark of the category, in a list that has several of them.
const TILE_SIDE: f32 = 18.0;

/// The room the mark buttons need at the end of an item.
const MARK_BUTTONS_WIDTH: f32 = 130.0;

/// The room for how far an item is, in a column of its own: `12.3 km`. It stands
/// before the name, for behind it the next column of items would be nearer.
const DISTANCE_WIDTH: f32 = 46.0;

/// Between the name and each of the words behind it.
const PIECE_GAP: f32 = 8.0;

/// The room of the box before the name.
const BOX_ROOM: f32 = 18.0;

/// How the item can be marked.
#[derive(Clone, Copy)]
pub(super) enum Marking<'a>
{
    /// In the save. `wanted` is what the user asked for and is not written yet.
    InSave { wanted: Option<bool> },
    /// Not in the save, and why.
    Refused(&'a str),
    /// The save says nothing about it: the user keeps their own mark.
    ByHand(Option<bool>),
}

/// The items a click on "Mark all" changes: those of the listed ones that can
/// be marked in the save and are not asked for that way already.
pub(super) fn items_to_mark(listed: &[(&ListedItem, Marking<'_>)], done: bool) -> Vec<ItemToMark>
{
    let would_change = |(item, marking): &&(&ListedItem, Marking<'_>)| {
        let is_done = item.state == MarkerState::Done;
        return item.state != MarkerState::Unknown
            && matches!(marking, Marking::InSave { wanted } if wanted.unwrap_or(is_done) != done);
    };
    return listed
        .iter()
        .filter(would_change)
        .map(|(item, _)| {
            return ItemToMark {
                category: item.category_id.clone(),
                item: item.id.clone(),
                is_done: item.state == MarkerState::Done,
            };
        })
        .collect();
}

pub(super) struct ItemCell<'a>
{
    pub(super) item: &'a ListedItem,
    pub(super) width: f32,
    pub(super) is_mapped: bool,
    /// What its category looks like, in a list that has items of several.
    pub(super) look: Option<CategoryLook<'a>>,
    pub(super) marking: Marking<'a>,
    /// The heading above says already what the item waits for.
    pub(super) is_reason_told: bool,
    /// How far it is, in a list that stands by the distance.
    pub(super) distance: Option<String>,
    /// The pointer is on its place, on the map beside the list.
    pub(super) is_lit: bool,
}

impl ItemCell<'_>
{
    pub(super) fn show(&self, ui: &mut egui::Ui) -> Option<ChecklistAction>
    {
        let mut action = None;
        let layout = egui::Layout::left_to_right(egui::Align::Center);
        ui.allocate_ui_with_layout(vec2(self.width, ITEM_ROW_HEIGHT), layout, |ui| {
            ui.set_min_width(self.width);
            let row = egui::Rect::from_min_size(ui.max_rect().min, vec2(self.width, ITEM_ROW_HEIGHT));
            if self.is_lit
            {
                light_row(ui, row.expand2(vec2(4.0, 0.0)));
            }
            if ui.rect_contains_pointer(row)
            {
                ui.painter().rect_filled(row.expand2(vec2(4.0, 0.0)), egui::CornerRadius::same(5), colors(ui).hovered);
                action = self.is_mapped.then(|| return ChecklistAction::Point(self.item.key()));
            }
            action = self.tick_box(ui).or(action.take());
            let taken = match self.marking
            {
                Marking::ByHand(_) => MARK_BUTTONS_WIDTH,
                Marking::InSave { .. } | Marking::Refused(_) => 0.0,
            };
            if let Some(distance) = &self.distance
            {
                let size = vec2(DISTANCE_WIDTH, ITEM_ROW_HEIGHT);
                ui.allocate_ui_with_layout(size, egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // The names stand below each other whatever the distances are.
                    ui.set_min_width(size.x);
                    ui.label(theme::muted(ui, distance.as_str()));
                });
            }
            if let Some(look) = self.look
            {
                self.tile(ui, look);
            }
            let room = ui.available_width() - taken;
            let name = ui.allocate_ui_with_layout(vec2(room, ITEM_ROW_HEIGHT), layout, |ui| return ui.add(self.label(ui, room))).inner;
            let (standing, worth) = (self.item.standing.as_ref(), self.item.worth.as_ref());
            let name = match has_hint(standing, worth)
            {
                true => name.on_hover_ui(|ui| facts_of_item(ui, &self.item.name, standing, worth)),
                false => name,
            };
            let name = if self.is_mapped { name.on_hover_cursor(egui::CursorIcon::PointingHand) } else { name };
            if self.is_mapped && name.clicked()
            {
                action = Some(self.show_on_map());
            }
            name.context_menu(|ui| {
                if let Some(chosen) = self.menu(ui)
                {
                    action = Some(chosen);
                    ui.close_menu();
                }
            });
            if let Marking::ByHand(marked) = self.marking
            {
                for (text, done) in [("done", true), ("missing", false)]
                {
                    let button = ui
                        .selectable_label(marked == Some(done), text)
                        .on_hover_text("The save does not record this item. Mark it yourself.");
                    if button.clicked()
                    {
                        action = Some(ChecklistAction::Mark {
                            category: self.item.category_id.clone(),
                            item: self.item.id.clone(),
                            done,
                        });
                    }
                }
            }
        });
        return action;
    }

    /// The mark of its category: hollow when it comes later and green when it is done, as
    /// on the cards.
    fn tile(&self, ui: &mut egui::Ui, look: CategoryLook<'_>)
    {
        let (area, response) = ui.allocate_exact_size(egui::Vec2::splat(TILE_SIDE), egui::Sense::hover());
        match when_of(self.item.state, self.item.standing.as_ref())
        {
            When::Now | When::Unsaid => look.paint_tile(ui.painter(), area),
            When::Later | When::Missed => look.paint_later_tile(ui, area),
            When::Done => look.paint_done_tile(ui, area),
        }
        response.on_hover_text(&self.item.category);
    }

    /// The box in front of the name. Clicking it asks for the other state.
    fn tick_box(&self, ui: &mut egui::Ui) -> Option<ChecklistAction>
    {
        let (wanted, can_mark) = match self.marking
        {
            Marking::InSave { wanted } => (wanted, true),
            Marking::Refused(_) | Marking::ByHand(_) => (None, false),
        };
        let state = match wanted
        {
            Some(true) => MarkerState::Done,
            Some(false) => MarkerState::Missing,
            None => self.item.state,
        };
        let shown = checklist_box(ui, state, can_mark, wanted.is_some());
        let shown = match self.marking
        {
            Marking::InSave { wanted: Some(true) } => shown.on_hover_text("To be marked done in the save. Click to take it back."),
            Marking::InSave { wanted: Some(false) } =>
            {
                shown.on_hover_text("To be marked not done in the save. Click to take it back.")
            }
            Marking::InSave { wanted: None } if state == MarkerState::Done => shown.on_hover_text("Click to mark it not done in the save"),
            Marking::InSave { wanted: None } => shown.on_hover_text("Click to mark it done in the save"),
            Marking::Refused(reason) => shown.on_hover_text(format!("It cannot be marked in the save: {reason}.")),
            Marking::ByHand(_) =>
            {
                shown.on_hover_text("The save does not say whether this is done. Mark it yourself at the end of the line.")
            }
        };
        return (can_mark && shown.clicked()).then(|| return self.want(state != MarkerState::Done));
    }

    /// What the item takes when nothing of its line is left out.
    pub(super) fn whole_width(&self, ui: &egui::Ui) -> f32
    {
        return self.width_with(ui, &self.pieces(ui));
    }

    /// What it takes with nothing but its name.
    pub(super) fn width_of_name(&self, ui: &egui::Ui) -> f32
    {
        return self.width_with(ui, self.pieces(ui).get(..1).unwrap_or_default());
    }

    fn width_with(&self, ui: &egui::Ui, pieces: &[Piece]) -> f32
    {
        let gap = ui.spacing().item_spacing.x;
        let tile = self.look.map_or(0.0, |_| return TILE_SIDE + gap);
        let distance = self.distance.as_ref().map_or(0.0, |_| return DISTANCE_WIDTH + gap);
        let buttons = if matches!(self.marking, Marking::ByHand(_)) { MARK_BUTTONS_WIDTH } else { 0.0 };
        let line = ui.fonts(|fonts| return fonts.layout_job(line_of_pieces(fonts, f32::INFINITY, PIECE_GAP, pieces)).size().x);
        // The name has a point less than the room there is.
        return BOX_ROOM + gap + tile + distance + line.ceil() + 2.0 + buttons;
    }

    fn label(&self, ui: &egui::Ui, room: f32) -> egui::Label
    {
        let text = ui.fonts(|fonts| return line_of_pieces(fonts, room - 1.0, PIECE_GAP, &self.pieces(ui)));
        return egui::Label::new(text).truncate().selectable(false).sense(egui::Sense::click());
    }

    /// The name and what stands behind it, what matters most first.
    fn pieces(&self, ui: &egui::Ui) -> Vec<Piece>
    {
        let style = ui.style();
        let font = egui::TextStyle::Body.resolve(style);
        let colors = colors(ui);
        let quiet = egui::FontId::proportional(theme::SMALL_SIZE);
        let is_done = self.item.state == MarkerState::Done;
        let mut pieces = vec![Piece::new(&self.item.name, &font, if is_done { colors.muted } else { colors.text })];
        let cost = self.item.standing.as_ref().filter(|_| return !is_done).and_then(ItemStanding::cost_beside_the_hint);
        let so_far = self.item.standing.as_ref().filter(|_| return !is_done).and_then(|standing| return standing.so_far_in_brief());
        pieces.extend(so_far.map(|so_far| return Piece::new(so_far, &quiet, colors.accent)));
        // In a list of one category the head says what each of them adds.
        let worth = self.item.worth.filter(|_| return self.look.is_some()).and_then(|worth| return worth.of_one_in_brief());
        pieces.extend(worth.map(|worth| return Piece::new(worth, &quiet, colors.done)));
        // Until when it can be done comes first; what does not fit after it is left out.
        // A price is to fit, so beside one the hint keeps to its short form.
        if let Some(standing) = self.item.standing.as_ref().filter(|_| return !self.is_reason_told)
            && let (Some(whole), Some(when)) = (standing.hint_to_the_end(), standing.hint())
        {
            let color = availability_color(&standing.availability).map_or(colors.muted, |mark| return theme::ink(ui, mark));
            pieces.push(if cost.is_some() { Piece::new(when, &quiet, color) } else { Piece::new(whole, &quiet, color).or_shorter(when) });
        }
        pieces.extend(cost.map(|cost| return Piece::new(cost, &quiet, colors.muted)));
        if self.look.is_some() && !says_its_category(self.item)
        {
            let category = &self.item.category;
            let kind = category.split_once(": ").map_or(category.as_str(), |(kind, _)| return kind);
            pieces.push(Piece::new(category, &quiet, colors.faint).or_shorter(kind));
        }
        // Who gives it, unless that is one of those who can be played: then they say it.
        let is_told = |person: &String| return self.item.characters.contains(person) || is_named_after(&self.item.name, person);
        let giver = self.item.person.as_ref().filter(|person| return !is_told(person));
        pieces.extend(giver.map(|person| return Piece::new(person, &quiet, colors.muted)));
        if !self.item.characters.is_empty()
        {
            pieces.push(Piece::new(self.item.characters.join(", "), &quiet, colors.muted));
        }
        if !self.item.hint.is_empty()
        {
            pieces.push(Piece::new(&self.item.hint, &quiet, colors.faint));
        }
        return pieces;
    }

    fn menu(&self, ui: &mut egui::Ui) -> Option<ChecklistAction>
    {
        let mut action = None;
        if self.is_mapped && ui.button("Show on the map").clicked()
        {
            action = Some(self.show_on_map());
        }
        match self.marking
        {
            Marking::InSave { wanted } =>
            {
                let will_be_done = wanted.unwrap_or(self.item.state == MarkerState::Done);
                let text = if will_be_done { "Mark as not done in the save" } else { "Mark as done in the save" };
                if ui.button(text).clicked()
                {
                    action = Some(self.want(!will_be_done));
                }
            }
            Marking::Refused(reason) =>
            {
                ui.add_enabled(false, egui::Button::new("Mark in the save")).on_disabled_hover_text(reason);
            }
            Marking::ByHand(_) => {}
        }
        if ui.button("Open in the save editor").clicked()
        {
            action = Some(ChecklistAction::Edit {
                category: self.item.category_id.clone(),
                item: self.item.id.clone(),
            });
        }
        return action;
    }

    fn want(&self, done: bool) -> ChecklistAction
    {
        return ChecklistAction::Want {
            category: self.item.category_id.clone(),
            item: self.item.id.clone(),
            done,
            is_done: self.item.state == MarkerState::Done,
        };
    }

    fn show_on_map(&self) -> ChecklistAction
    {
        return ChecklistAction::ShowOnMap {
            category: self.item.category_id.clone(),
            item: self.item.id.clone(),
        };
    }
}

/// Whether the name of an item has more than half of the words of its category in it, as
/// "Stunt jump 16" has. A mission and its medal have one name, and only their categories
/// tell them apart.
fn says_its_category(item: &ListedItem) -> bool
{
    let (name, category) = (item.name.to_lowercase(), item.category.to_lowercase());
    let words: Vec<&str> = category.split_whitespace().map(|word| return word.trim_end_matches('s')).collect();
    let said = words.iter().filter(|word| return name.contains(**word)).count();
    return said > words.len() / 2;
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn item(id: &str, state: MarkerState) -> ListedItem
    {
        return ListedItem {
            category_id: "tags".to_string(),
            category: "Tags".to_string(),
            id: id.to_string(),
            name: id.to_string(),
            state,
            place: None,
            is_needed: None,
            worth: None,
            hint: String::new(),
            standing: None,
            person: None,
            characters: Vec::new(),
        };
    }

    #[test]
    fn a_name_that_says_its_category_does_not_say_it_twice()
    {
        let of = |name: &str, category: &str| return ListedItem { category: category.to_string(), ..item(name, MarkerState::Missing) };
        assert!(says_its_category(&of("Stunt jump 16", "Stunt jumps")));
        assert!(says_its_category(&of("CD 40", "CDs")));
        assert!(says_its_category(&of("Flight under a bridge 7", "Under the bridge")));
        assert!(!says_its_category(&of("Marriage Counseling", "Gold medals: missions")));
        assert!(!says_its_category(&of("Fire truck, level 1", "Diversion levels")));
    }

    #[test]
    fn mark_all_changes_the_listed_items_and_no_others()
    {
        let marking = |item: &ListedItem| {
            return match item.id.as_str()
            {
                "fixed" => Marking::Refused("the game works it out"),
                "own" => Marking::ByHand(None),
                "asked" => Marking::InSave { wanted: Some(true) },
                _ => Marking::InSave { wanted: None },
            };
        };
        let ids = |items: &[ListedItem], done: bool| {
            let listed: Vec<(&ListedItem, Marking<'_>)> = items.iter().map(|item| return (item, marking(item))).collect();
            return items_to_mark(&listed, done).into_iter().map(|item| return item.item).collect::<Vec<String>>();
        };
        // The list holds what a search or the filter let through.
        let to_do = [
            item("open", MarkerState::Missing),
            item("fixed", MarkerState::Missing),
            item("own", MarkerState::Unknown),
            item("asked", MarkerState::Missing),
        ];
        assert_eq!(ids(&to_do, true), ["open"], "nothing but what is listed and would change");
        assert_eq!(ids(&to_do, false), ["asked"], "takes back what was asked for");
        assert!(ids(&[], true).is_empty(), "no button for an empty list");
        assert_eq!(ids(&[item("open", MarkerState::Missing), item("found", MarkerState::Done)], false), ["found"]);
    }
}
