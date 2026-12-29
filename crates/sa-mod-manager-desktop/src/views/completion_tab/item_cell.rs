//! One item in the checklist: its box, its name and what can be done with it.

use eframe::egui::{self, Galley, pos2, text::{LayoutJob, TextFormat, TextWrapping}, vec2};
use std::sync::Arc;
use super::{ChecklistAction, ItemToMark};
use super::bunch::name_below;
use super::listing::ListedItem;
use super::item_row::facts_of_item;
use super::item_table::{ItemTable, NUMBERS, RowWidths, WORDS, with_gaps, without_its_place};
use super::sections::{When, when_of};
use super::super::compact_text::{Piece, as_sentence, is_named_after};
use super::super::fact_table::{row, value};
use super::super::found_words::{from_what_was_found, is_found_in, with_found};
use super::super::hint::{Explained, Hint, hint_below, title_of_card};
use super::super::hints;
use super::super::map_view::light_row;
use super::super::state_marks::{CategoryLook, availability_color, checklist_box, state_sign};
use super::super::super::theme::{self, colors};
use super::super::super::window::KnownPlace;
use super::super::page_parts::counted;
use crate::capabilities::progress::{Availability, ItemStanding};
use crate::capabilities::search_words::SearchWords;
use crate::capabilities::world_map::MarkerState;

pub(super) const ITEM_ROW_HEIGHT: f32 = 25.0;

/// The icon of the item, or the mark of its category.
pub(super) const TILE_SIDE: f32 = 20.0;

/// The room for how far an item is, in a column of its own: `12.3 km`. It stands
/// before the name, for behind it the next column of items would be nearer.
pub(super) const DISTANCE_WIDTH: f32 = 46.0;

/// Between the name of several things at one spot and each of the words behind it.
pub(super) const PIECE_GAP: f32 = 8.0;

/// Between a name that is longer than most and the words behind it.
const LEAST_GAP: f32 = 9.0;

/// Between the box, the distance, the icon and the name.
pub(super) const PART_GAP: f32 = 12.0;

/// The room of the box before the name.
pub(super) const BOX_ROOM: f32 = 18.0;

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

/// Whether its category or its district has the words of the search: what the headings of a
/// list say of all that is below them.
pub(super) fn is_found_by_a_heading(item: &ListedItem, search: &str) -> bool
{
    let words = SearchWords::new(search);
    return !words.is_empty() && words.left_by(&headings(item)).is_empty();
}

/// What stands above the items of a list: their category and their district.
fn headings(item: &ListedItem) -> Vec<&str>
{
    let area = item.place.as_ref().and_then(|place| return place.area.as_deref());
    return std::iter::once(item.category.as_str()).chain(area).collect();
}

/// What is said of the item that has the words of the search, where nothing else of it has
/// them to say why it is listed.
pub(super) fn found_fact<'i>(item: &'i ListedItem, search: &str) -> Option<&'i str>
{
    let mut told = headings(item);
    told.extend([Some(item.name.as_str()), item.person.as_deref()].into_iter().flatten());
    return item.standing.as_ref()?.facts.with_words(&SearchWords::new(search).left_by(&told));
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
    /// Its place can be seen in three dimensions.
    pub(super) can_be_visited: bool,
    /// What it looks like, in a list whose items do not all look alike.
    pub(super) look: Option<CategoryLook<'a>>,
    /// The list has items of several categories, so each says which is its own.
    pub(super) is_mixed: bool,
    pub(super) marking: Marking<'a>,
    /// Some items of the list have a box, and the names of the others stand below theirs.
    pub(super) has_boxes: bool,
    /// The heading above says already what the item waits for.
    pub(super) is_reason_told: bool,
    /// What it waits for stands in the same list, so the line says how far off it is.
    pub(super) waits_in_list: bool,
    /// It has no place on a map to go to, so the line says how it is got.
    pub(super) tells_how: bool,
    /// How far it is, in a list that stands by the distance.
    pub(super) distance: Option<String>,
    /// The pointer is on its place, on the map beside the list.
    pub(super) is_lit: bool,
    /// It stands below the row of its spot, which has this title and says what they share.
    pub(super) below: Option<&'a str>,
    /// The words that its name begins with, where a heading above it says them.
    pub(super) titled_by: Option<&'a str>,
    /// Others of the list begin with the same words up to a colon.
    pub(super) shares_its_beginning: bool,
    /// What was searched for: it stands out where the line has it.
    pub(super) search: &'a str,
}

/// The icon of an item: hollow when it comes later and green when it is done, as on the cards.
pub(super) fn paint_tile_of(ui: &egui::Ui, area: egui::Rect, look: CategoryLook<'_>, item: &ListedItem)
{
    match when_of(item.state, item.standing.as_ref())
    {
        When::Now | When::Unsaid => look.paint_tile(ui.painter(), area),
        When::Later | When::Missed => look.paint_later_tile(ui, area),
        When::Done => look.paint_done_tile(ui, area),
    }
}

/// The line that the letters of one line of text stand on, from its top.
fn baseline(line: &Galley) -> f32
{
    return line.rows.first().and_then(|row| return row.glyphs.first()).map_or(line.size().y, |letter| return letter.pos.y);
}

/// What a row tells, from the name to the price.
struct Told
{
    name: LayoutJob,
    words: [Option<Piece>; WORDS],
    numbers: [Option<Piece>; NUMBERS],
}

impl ItemCell<'_>
{
    /// The row, with what stands behind the name at the edges of this table.
    pub(super) fn show(&self, ui: &mut egui::Ui, table: &ItemTable) -> Option<ChecklistAction>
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
            action = self.sign(ui).or(action.take());
            if let Some(distance) = &self.distance
            {
                let size = vec2(DISTANCE_WIDTH, ITEM_ROW_HEIGHT);
                ui.allocate_ui_with_layout(size, egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // The names stand below each other whatever the distances are.
                    ui.set_min_width(size.x);
                    ui.label(theme::muted(ui, distance.as_str())).explained(&hints::completion::DISTANCE);
                });
            }
            if let Some(look) = self.look
            {
                self.tile(ui, look);
            }
            else if self.below.is_some()
            {
                ui.allocate_exact_size(egui::Vec2::splat(TILE_SIDE), egui::Sense::hover());
            }
            let (area, name) = ui.allocate_exact_size(vec2(ui.available_width(), ITEM_ROW_HEIGHT), egui::Sense::click());
            name.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &self.item.name));
            self.paint_told(ui, row.left(), area, table);
            let hint = if self.is_mapped { &hints::completion::ITEM } else { &hints::completion::ITEM_WITHOUT_PLACE };
            let name = name.explained_by(|ui| self.about(ui, "", hint));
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
        });
        return action;
    }

    /// The name with the numbers and the words behind it, each at its edge, or right behind a
    /// name that is longer than most.
    fn paint_told(&self, ui: &egui::Ui, left: f32, area: egui::Rect, table: &ItemTable)
    {
        let Told { name: mut line, words, numbers } = self.told(ui);
        let numbers = numbers.map(|number| return number.and_then(|number| return ui.fonts(|fonts| return number.in_column(fonts, f32::INFINITY).map(|line| return fonts.layout_job(line)))));
        let taken: f32 = numbers.iter().flatten().map(|number| return number.size().x + LEAST_GAP).sum();
        line.wrap = TextWrapping::truncate_at_width((area.width() - taken).max(0.0));
        // What was found is marked once, where it says why the row is there.
        let ink = theme::ink(ui, colors(ui).accent);
        let mut is_told = is_found_in(self.search, &line.text);
        let name = ui.fonts(|fonts| return fonts.layout_job(with_found(line, self.search, ink)));
        let foot = area.center().y - name.size().y / 2.0 + baseline(&name);
        let mut edge = area.left() + name.size().x;
        // Small letters stand on the line of the name.
        let paint = |begins: f32, galley: Arc<Galley>| ui.painter().galley(pos2(begins, foot - baseline(&galley)), galley, colors(ui).text);
        paint(area.left(), name);
        for (number, ends) in numbers.into_iter().zip(table.numbers)
        {
            if let Some(number) = number
            {
                let begins = (left + ends - number.size().x).max(edge + LEAST_GAP);
                edge = begins + number.size().x;
                paint(begins, number);
            }
        }
        for (word, begins) in words.into_iter().zip(table.words)
        {
            let begins = (left + begins).max(edge + LEAST_GAP);
            let line = word.and_then(|word| return ui.fonts(|fonts| return word.in_column(fonts, area.right() - begins)));
            if let Some(line) = line
            {
                let search = if is_told { "" } else { self.search };
                is_told = is_told || is_found_in(self.search, &line.text);
                let word = ui.fonts(|fonts| return fonts.layout_job(with_found(line, search, ink)));
                edge = begins + word.size().x;
                paint(begins, word);
            }
        }
    }

    /// The card of the item: how it stands, what it is and where, what is known of it, what
    /// a click does `now`, and below that what there is to say about all of its kind.
    pub(super) fn about(&self, ui: &mut egui::Ui, now: &str, hint: &Hint)
    {
        let item = self.item;
        let ink = colors(ui).text;
        title_of_card(ui, &item.name);
        let needed = match item.is_needed
        {
            Some(true) => "Yes, the game's own 100% needs it",
            Some(false) => "No, it is extra content",
            None => "",
        };
        let characters = item.characters.join(", ");
        let place = self.place_in_words();
        let known = [
            ("State", self.state_in_words()),
            ("Kind", item.category.as_str()),
            ("Given by", item.person.as_deref().unwrap_or_default()),
            ("Who can", characters.as_str()),
            ("Counts", needed),
            ("Place", place.as_str()),
        ];
        for (label, words) in known.into_iter().filter(|(_, words)| return !words.is_empty())
        {
            row(ui, label, |ui| value(ui, words, ink));
        }
        facts_of_item(ui, item.standing.as_ref(), item.worth.as_ref());
        if !now.is_empty()
        {
            row(ui, "Now", |ui| value(ui, now, theme::ink(ui, colors(ui).accent)));
        }
        hint_below(ui, hint);
    }

    /// How it stands, and who says so.
    fn state_in_words(&self) -> &'static str
    {
        return match (self.marking, self.item.state)
        {
            (Marking::InSave { wanted: Some(true) }, _) => "Marked as done, which is not in the save yet",
            (Marking::InSave { wanted: Some(false) }, _) => "Marked as not done, which is not in the save yet",
            (Marking::ByHand(Some(true)), _) => "Done, by your own mark",
            (Marking::ByHand(Some(false)), _) => "Not done, by your own mark",
            (_, MarkerState::Done) => "Done",
            (_, MarkerState::Missing) => "Not done yet",
            (_, MarkerState::Unknown) => "The save does not record it",
        };
    }

    /// The district and the region, and how far it is in a list that stands by that.
    fn place_in_words(&self) -> String
    {
        let place = self.item.place.as_ref();
        let area = place.and_then(KnownPlace::district_in_words);
        let area = area.as_deref();
        let region = place.and_then(|place| return place.region.as_deref()).filter(|region| return Some(*region) != area);
        let away = self.distance.as_ref().filter(|distance| return !distance.is_empty()).map(|distance| return format!("{distance} away"));
        return [area, region, away.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(", ");
    }

    /// Its icon, with who gives it or what it belongs to.
    fn tile(&self, ui: &mut egui::Ui, look: CategoryLook<'_>)
    {
        let (area, response) = ui.allocate_exact_size(egui::Vec2::splat(TILE_SIDE), egui::Sense::hover());
        paint_tile_of(ui, area, look, self.item);
        let name = self.item.person.as_ref().filter(|_| return !self.is_mixed).unwrap_or(&self.item.category);
        response.explained(hints::completion::ITEM_ICON.named(name).now(self.state_in_words()));
    }

    /// Whether something stands before the icon and the name. The icon tells the state as
    /// well, so with one the room is free where nothing can be marked.
    pub(super) fn has_sign(&self) -> bool
    {
        return self.has_boxes || (self.look.is_none() && self.below.is_none());
    }

    /// What stands in front of the name: a box to click, or what the save says.
    fn sign(&self, ui: &mut egui::Ui) -> Option<ChecklistAction>
    {
        if let Marking::Refused(reason) = self.marking
        {
            if self.has_sign()
            {
                let refused = format!("It cannot be marked in the save: {reason}");
                // Among boxes that can be ticked, one that cannot is a pale box and no point.
                let sign = if self.has_boxes { checklist_box(ui, self.item.state, false, false) } else { state_sign(ui, self.item.state) };
                sign.explained(hints::completion::STATE_SIGN.now(self.state_in_words()).refused(refused));
            }
            return None;
        }
        let hint = if matches!(self.marking, Marking::ByHand(_)) { &hints::completion::OWN_MARK } else { &hints::completion::SAVE_MARK };
        let shown = checklist_box(ui, self.shown_state(), true, self.is_asked()).explained(hint.now(self.click_in_words().unwrap_or_default()));
        return shown.clicked().then(|| return self.clicked()).flatten();
    }

    /// Whether a click can mark it: in the save, or as the user's own.
    pub(super) fn can_be_ticked(&self) -> bool
    {
        return !matches!(self.marking, Marking::Refused(_));
    }

    /// Whether the save is to be changed for it.
    pub(super) fn is_asked(&self) -> bool
    {
        return matches!(self.marking, Marking::InSave { wanted: Some(_) });
    }

    /// Its state as it will be once what is asked for is in the save.
    pub(super) fn shown_state(&self) -> MarkerState
    {
        return match self.marking
        {
            Marking::InSave { wanted: Some(true) } => MarkerState::Done,
            Marking::InSave { wanted: Some(false) } => MarkerState::Missing,
            _ => self.item.state,
        };
    }

    /// What a click on its box asks for: the other state, or the user's own mark where the
    /// save does not record it. Without a box a click shows where it is.
    pub(super) fn clicked(&self) -> Option<ChecklistAction>
    {
        return match self.marking
        {
            Marking::InSave { .. } => Some(self.want(self.shown_state() != MarkerState::Done)),
            Marking::ByHand(marked) => Some(self.mark_own(after_a_click(marked))),
            Marking::Refused(_) => self.is_mapped.then(|| return self.show_on_map()),
        };
    }

    /// The same in words; nothing where a click does nothing.
    pub(super) fn click_in_words(&self) -> Option<&'static str>
    {
        return match self.marking
        {
            Marking::InSave { wanted: Some(true) } => Some("To be marked done in the save. Click to take it back."),
            Marking::InSave { wanted: Some(false) } => Some("To be marked not done in the save. Click to take it back."),
            Marking::InSave { wanted: None } if self.item.state == MarkerState::Done => Some("Click to mark it not done in the save"),
            Marking::InSave { wanted: None } => Some("Click to mark it done in the save"),
            Marking::ByHand(None) => Some("The save does not say whether this is done. Click to mark it done yourself."),
            Marking::ByHand(Some(true)) => Some("You marked it done yourself. Click to mark it not done."),
            Marking::ByHand(Some(false)) => Some("You marked it not done yourself. Click to take your mark away."),
            Marking::Refused(_) => self.is_mapped.then_some("Click to see where it is"),
        };
    }

    /// What it takes with nothing but its name and its numbers.
    pub(super) fn width_of_name(&self, ui: &egui::Ui) -> f32
    {
        let RowWidths { name, numbers, .. } = self.widths(ui);
        return name + with_gaps(&numbers);
    }

    /// How much room each part of the row takes.
    pub(super) fn widths(&self, ui: &egui::Ui) -> RowWidths
    {
        let tile = if self.look.is_some() || self.below.is_some() { TILE_SIDE + PART_GAP } else { 0.0 };
        let distance = self.distance.as_ref().map_or(0.0, |_| return DISTANCE_WIDTH + PART_GAP);
        let sign = if self.has_sign() { BOX_ROOM + PART_GAP } else { 0.0 };
        let told = self.told(ui);
        return ui.fonts(|fonts| {
            let width = |piece: Option<Piece>| return piece.map_or(0.0, |piece| return piece.width(fonts).ceil());
            // The name has a point less than the room there is.
            let name = sign + tile + distance + fonts.layout_job(told.name).size().x.ceil() + 1.0;
            return RowWidths { name, words: told.words.map(width), numbers: told.numbers.map(width) };
        });
    }

    /// The name and what stands behind it.
    fn told(&self, ui: &egui::Ui) -> Told
    {
        let quiet = egui::FontId::proportional(theme::SMALL_SIZE);
        let colors = colors(ui);
        let is_done = self.item.state == MarkerState::Done;
        let standing = self.item.standing.as_ref().filter(|_| return !is_done);
        let so_far = standing.and_then(ItemStanding::so_far_in_brief).map(|so_far| return Piece::new(so_far, &quiet, colors.accent));
        // In a list of one category the head says what each of them adds.
        let worth = self.item.worth.filter(|_| return self.is_mixed).and_then(|worth| return worth.of_one_in_brief());
        let worth = worth.map(|worth| return Piece::new(worth, &quiet, colors.muted));
        let cost = standing.and_then(|standing| {
            let ink = if standing.is_affordable() { colors.text } else { colors.muted };
            return standing.cost().map(|cost| return Piece::new(cost, &quiet, ink));
        });
        // Until when it can be done.
        let when = self.item.standing.as_ref().filter(|_| return !self.is_reason_told).and_then(|standing| {
            let ink = availability_color(&standing.availability).map_or(colors.muted, |mark| return theme::ink(ui, mark));
            if let Availability::Later(waiting) = &standing.availability
                && self.waits_in_list
                && waiting.missions > 0
            {
                let missions = counted(waiting.missions, "mission", "missions");
                // Other things have to be done as well. The card of the item names them.
                let others = waiting.away.saturating_sub(waiting.missions);
                let more = if others > 0 { format!(", +{others}") } else { String::new() };
                return Some(Piece::new(format!("{missions} away{more}"), &quiet, colors.muted).or_shorter(format!("{missions} away")));
            }
            return Some(Piece::new(standing.hint_to_the_end()?, &quiet, ink).or_shorter(standing.hint()?));
        });
        let found = found_fact(self.item, self.search).map(|fact| return Piece::new(fact, &quiet, colors.muted).or_shorter(from_what_was_found(fact, self.search)));
        let how = standing.filter(|standing| return self.tells_how && standing.cost().is_none()).and_then(|standing| return standing.facts.note.as_deref());
        let how = how.map(|how| return Piece::new(how.trim_end_matches('.'), &quiet, colors.faint));
        let when = found.or(when).or(how);
        let numbers = [so_far, worth, cost];
        if let Some(title) = self.below
        {
            let name = self.name_line(ui, name_below(&self.item.name, title));
            return Told { name, words: [when, None, None, None, None], numbers };
        }
        let category = Some(&self.item.category).filter(|_| return self.is_mixed && !says_its_category(self.item)).map(|category| {
            let kind = category.split_once(": ").map_or(category.as_str(), |(kind, _)| return kind);
            return Piece::new(category, &quiet, colors.faint).or_shorter(kind);
        });
        // Who gives it, unless that is one of those who can be played: then they say it.
        let is_told = |person: &String| return self.item.characters.contains(person) || is_named_after(&self.item.name, person);
        let giver = self.item.person.as_ref().filter(|person| return !is_told(person)).map(|person| return Piece::new(person, &quiet, colors.muted));
        let characters = Some(self.item.characters.join(", ")).filter(|names| return !names.is_empty()).map(|names| return Piece::new(names, &quiet, colors.muted));
        let (name, district) = self.name_and_district();
        let district = district.map(|district| return Piece::new(district, &quiet, colors.faint));
        return Told { name: self.name_line(ui, name), words: [when, category, giver, characters, district], numbers };
    }

    /// The name and the district, which many a shop has in brackets behind its name.
    fn name_and_district(&self) -> (&str, Option<&str>)
    {
        let area = self.item.place.as_ref().and_then(|place| return place.area.as_deref());
        let hint = Some(self.item.hint.as_str()).filter(|hint| return !hint.is_empty());
        let (name, district) = match without_its_place(&self.item.name, area)
        {
            Some((name, place)) if hint.is_none() => (name, Some(place)),
            _ => (self.item.name.as_str(), hint),
        };
        return (self.titled_by.map_or(name, |title| return name_below(name, title)), district);
    }

    /// The name, with less weight on what others begin with as well.
    fn name_line(&self, ui: &egui::Ui, name: &str) -> LayoutJob
    {
        let font = egui::TextStyle::Body.resolve(ui.style());
        let colors = colors(ui);
        let ink = if self.item.state == MarkerState::Done { colors.muted } else { colors.text };
        let mut line = LayoutJob::default();
        let shared = name.find(": ").filter(|_| return self.shares_its_beginning).map_or(0, |colon| return colon.saturating_add(2));
        let (beginning, own) = name.split_at_checked(shared).unwrap_or(("", name));
        if !beginning.is_empty()
        {
            line.append(beginning, 0.0, TextFormat::simple(font.clone(), colors.muted));
        }
        line.append(own, 0.0, TextFormat::simple(font, ink));
        return line;
    }

    pub(super) fn menu(&self, ui: &mut egui::Ui) -> Option<ChecklistAction>
    {
        let mut action = None;
        let offer = |ui: &mut egui::Ui, hint: &'static Hint| return ui.button(hint.name).explained(hint).clicked();
        if self.is_mapped && offer(ui, &hints::completion::MAP_OF_ITEM)
        {
            action = Some(self.show_on_map());
        }
        if self.can_be_visited && offer(ui, &hints::completion::VISIT_ITEM)
        {
            action = Some(ChecklistAction::Visit { category: self.item.category_id.clone(), item: self.item.id.clone() });
        }
        match self.marking
        {
            Marking::InSave { wanted } =>
            {
                let will_be_done = wanted.unwrap_or(self.item.state == MarkerState::Done);
                let hint = if will_be_done { &hints::completion::MARK_NOT_DONE } else { &hints::completion::MARK_DONE };
                if offer(ui, hint)
                {
                    action = Some(self.want(!will_be_done));
                }
            }
            Marking::Refused(reason) =>
            {
                let hint = &hints::completion::MARK_REFUSED;
                ui.add_enabled(false, egui::Button::new(hint.name)).explained(hint.refused(as_sentence(reason)));
            }
            Marking::ByHand(marked) =>
            {
                let marks = [
                    (&hints::completion::OWN_DONE, Some(true)),
                    (&hints::completion::OWN_NOT_DONE, Some(false)),
                    (&hints::completion::OWN_NONE, None),
                ];
                for (hint, mark) in marks
                {
                    if mark != marked && offer(ui, hint)
                    {
                        action = Some(self.mark_own(mark));
                    }
                }
            }
        }
        if offer(ui, &hints::completion::OPEN_IN_EDITOR)
        {
            action = Some(ChecklistAction::Edit {
                category: self.item.category_id.clone(),
                item: self.item.id.clone(),
            });
        }
        return action;
    }

    /// Keep the user's own mark, or none.
    fn mark_own(&self, done: Option<bool>) -> ChecklistAction
    {
        return ChecklistAction::Mark { category: self.item.category_id.clone(), item: self.item.id.clone(), done };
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

/// The user's own mark after a click on its box: done, not done, and none in turn.
fn after_a_click(marked: Option<bool>) -> Option<bool>
{
    return match marked
    {
        None => Some(true),
        Some(true) => Some(false),
        Some(false) => None,
    };
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::capabilities::progress::Facts;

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
    fn a_fact_says_why_an_item_is_listed_only_where_nothing_else_does()
    {
        let facts = Facts { note: Some("Guarded by bikers, who like tags.".to_string()), ..Facts::default() };
        let standing = ItemStanding { availability: Availability::Now { ends: None }, facts, name: String::new(), category: String::new() };
        let truck = ListedItem { standing: Some(standing), ..item("Peterliner", MarkerState::Missing) };
        assert_eq!(found_fact(&truck, "bikers"), Some("Guarded by bikers, who like tags."));
        assert_eq!(found_fact(&truck, "peter"), None, "the name has it");
        assert_eq!(found_fact(&truck, "TAGS"), None, "the category has it");
        assert_eq!((is_found_by_a_heading(&truck, "TAGS"), is_found_by_a_heading(&truck, "peter")), (true, false));
        assert_eq!((found_fact(&truck, ""), found_fact(&item("Peterliner", MarkerState::Done), "bikers")), (None, None));
    }

    #[test]
    fn what_cannot_be_marked_has_no_box_and_leaves_its_room_to_the_name()
    {
        let mission = item("mission", MarkerState::Missing);
        let look = Some(CategoryLook::new(1, None));
        let cell = |look: Option<CategoryLook<'static>>, has_boxes: bool| {
            return ItemCell { item: &mission, width: 0.0, is_mapped: true, can_be_visited: true, look, is_mixed: false, marking: Marking::Refused("the game works it out"), has_boxes, is_reason_told: false, waits_in_list: false, tells_how: false, distance: None, is_lit: false, below: None, search: "", titled_by: None, shares_its_beginning: false };
        };
        assert!(!cell(look, false).has_sign(), "the icon says enough");
        assert!(cell(look, true).has_sign(), "the names stand below each other");
        assert!(cell(None, false).has_sign(), "a point or a tick stands before a bare name");
        let _ = egui::Context::default().run(egui::RawInput::default(), |context| {
            egui::CentralPanel::default().show(context, |ui| {
                let saved = cell(look, true).widths(ui).name - cell(look, false).widths(ui).name;
                assert!((saved - BOX_ROOM - PART_GAP).abs() < 0.01, "{saved}");
            });
        });
    }

    #[test]
    fn the_box_of_an_own_mark_goes_round_to_no_mark()
    {
        let mut marked = None;
        let turns = [(); 3].map(|()| {
            marked = after_a_click(marked);
            return marked;
        });
        assert_eq!(turns, [Some(true), Some(false), None]);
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
