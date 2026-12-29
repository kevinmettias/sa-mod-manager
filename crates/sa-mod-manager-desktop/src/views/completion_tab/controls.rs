//! The lines that say what the checklist lists: the search with where, for whom and by
//! what the items are put together, and the filters below it.

use eframe::egui::{self, Key, vec2};
use super::super::super::window::{CardOrder, Checklist, ChecklistFilter, ChecklistGrouping};
use super::super::chips::{Chip, NamePicker, choice, counted_row};
use super::super::hint::{Explained, Hint, Said};
use super::super::hints;
use super::super::page_parts::{picker, thousands};
use super::super::icons::{ICON_BUTTON_SIDE, ICON_SIDE, Icon, icon_button};
use super::super::super::theme::colors;
use super::kept_lists::character_figures;
use super::listing::{FilterCounts, NO_PLACE, grouping_to_show};
use crate::capabilities::world_map::regions::Tally;
use std::collections::BTreeSet;

/// The search takes what the other controls leave it, between these widths.
const NARROWEST_SEARCH: f32 = 148.0;
/// It gives way that far only when the pickers have their second width already.
const EASY_SEARCH: f32 = 200.0;
const WIDEST_SEARCH: f32 = 420.0;

/// What the field takes beside the width of its text: the glass, the cross, and
/// the gap to what stands next to it.
const SEARCH_MARGINS: f32 = 76.0;

/// What the pickers and the icons beside the search take, each with the gap beside it. A
/// picker has a second width, for a row in which all of them have no room otherwise.
const REGION_WIDTHS: [f32; 2] = [160.0, 134.0];
const CHARACTER_WIDTHS: [f32; 2] = [140.0, 120.0];
const GROUPING_WIDTHS: [f32; 2] = [176.0, 146.0];
const PICKER_GAP: f32 = 10.0;
const ICONS_WIDTH: f32 = 156.0;

/// From this width on the search has the room to say all that it looks through, and from this
/// one on what it is for.
const WIDE_SEARCH: f32 = 265.0;
const USUAL_SEARCH: f32 = 170.0;

/// What was clicked beside the filters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ControlClick
{
    OpenAll,
    CloseAll,
    Export,
}

/// What the two buttons that open and close act on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Foldable
{
    Nothing,
    Groups,
    /// The groups are districts, and stand by regions.
    GroupsAndRegions,
}

impl Foldable
{
    /// What the button that closes does, and the one that opens.
    fn hints(self) -> [&'static Hint; 2]
    {
        return match self
        {
            Self::Nothing | Self::Groups => [&hints::completion::CLOSE_GROUPS, &hints::completion::OPEN_GROUPS],
            Self::GroupsAndRegions => [&hints::completion::CLOSE_DISTRICTS, &hints::completion::OPEN_DISTRICTS],
        };
    }
}

/// What the user sets here.
pub(super) struct ViewSettings<'a>
{
    pub(super) search: &'a mut String,
    pub(super) filter: &'a mut ChecklistFilter,
    pub(super) grouping: &'a mut ChecklistGrouping,
    pub(super) order: &'a mut CardOrder,
    pub(super) counted_only: &'a mut bool,
    pub(super) region: &'a mut Option<String>,
    pub(super) character: &'a mut Option<String>,
}

/// What the controls have to know besides their own settings.
pub(super) struct Offered<'a>
{
    pub(super) has_places: bool,
    pub(super) has_player: bool,
    pub(super) is_placing: bool,
    /// The package says what the game's own 100% needs.
    pub(super) tells_needed: bool,
    /// The package says what each category adds to the game's own percentage.
    pub(super) has_gains: bool,
    /// The package says when the items can be done.
    pub(super) has_story: bool,
    /// Whether something ends soon in this save, and whether something was missed. A filter
    /// for nothing only takes room; these do not depend on the search, so that no button
    /// goes while somebody types.
    pub(super) has_ending_and_missed: [bool; 2],
    /// Whether the package says who gives something.
    pub(super) has_people: bool,
    /// The cities and counties of the game with what is done there; none where
    /// there is nothing to tell apart.
    pub(super) regions: Vec<(&'a str, Tally)>,
    /// Whom the player can be, with what each of them has done of all they can do;
    /// none where everyone can do everything.
    pub(super) characters: Vec<(&'a str, Tally)>,
    /// The regions are larger than the districts, and not those by another name.
    pub(super) has_wide_regions: bool,
}

impl<'a> Offered<'a>
{
    pub(super) fn by(checklist: &'a Checklist, regions: Vec<(&'a str, Tally)>, is_placing: bool) -> Self
    {
        // What has no place is no region to choose between.
        let count = regions.iter().filter(|(name, _)| return *name != NO_PLACE).count();
        return Self {
            has_places: !checklist.places.is_empty(),
            has_player: !checklist.players.is_empty(),
            is_placing,
            tells_needed: checklist.data.progress.tells_needed(),
            has_gains: checklist.data.progress.game_gains(&checklist.report).iter().any(Option::is_some),
            has_story: checklist.report.story.is_some(),
            has_ending_and_missed: checklist.report.story.as_ref().map_or([false; 2], |story| return story.has_ending_and_missed()),
            has_people: checklist.report.story.as_ref().is_some_and(|story| return !story.people().is_empty()),
            has_wide_regions: are_wide(checklist, count),
            regions: if count > 1 { regions } else { Vec::new() },
            characters: character_figures(checklist),
        };
    }

    /// The orders of the cards that this game and this save have the figures for.
    fn orders(&self) -> impl Iterator<Item = CardOrder>
    {
        let (has_story, has_player, has_gains) = (self.has_story, self.has_player, self.has_gains);
        return CardOrder::ALL.into_iter().filter(move |order| {
            return match order
            {
                CardOrder::MostNow => has_story,
                CardOrder::Nearest => has_player,
                CardOrder::MostToGain => has_gains,
                CardOrder::Game | CardOrder::NearlyDone | CardOrder::Name => true,
            };
        });
    }

    /// The grouping that is shown when `wanted` was chosen; none while the
    /// places it needs are still being read.
    pub(super) fn grouping_to_show(&self, wanted: ChecklistGrouping) -> Option<ChecklistGrouping>
    {
        let is_known = match wanted
        {
            ChecklistGrouping::Nearest => self.has_player,
            ChecklistGrouping::Category | ChecklistGrouping::Area => self.has_places,
            ChecklistGrouping::Region => self.has_wide_regions && !self.regions.is_empty(),
            ChecklistGrouping::Story => self.has_story,
            ChecklistGrouping::Person => self.has_people,
        };
        return grouping_to_show(wanted, is_known, self.is_placing);
    }
}

/// Whether each of `regions` holds two districts or more, on average.
fn are_wide(checklist: &Checklist, regions: usize) -> bool
{
    let districts: BTreeSet<&str> = checklist.places.iter().flatten().flatten().filter_map(|place| return place.area.as_deref()).collect();
    return regions <= districts.len() / 2;
}

pub(super) fn controls(ui: &mut egui::Ui, view: ViewSettings<'_>, offered: &Offered<'_>, counts: &FilterCounts, foldable: Foldable) -> Option<ControlClick>
{
    let mut clicked = None;
    let before = (view.region.clone(), *view.grouping);
    let ViewSettings { search, filter, grouping, order, counted_only, region, character } = view;
    let all = [(Picker::Region, REGION_WIDTHS), (Picker::Character, CHARACTER_WIDTHS), (Picker::Grouping, GROUPING_WIDTHS)];
    let pickers: Vec<(Picker, [f32; 2])> = all
        .into_iter()
        .filter(|(picker, _)| {
            return match picker
            {
                Picker::Region => !offered.regions.is_empty(),
                Picker::Character => !offered.characters.is_empty(),
                Picker::Grouping => true,
            };
        })
        .collect();
    let widths: Vec<[f32; 2]> = pickers.iter().map(|(_, widths)| return *widths).collect();
    let (count, is_tight) = beside_search(ui.available_width(), &widths);
    let (beside, below) = pickers.split_at(count);
    let beside: Vec<(Picker, f32)> = beside.iter().map(|(picker, [usual, tight])| return (*picker, if is_tight { *tight } else { *usual })).collect();
    let mut show = |ui: &mut egui::Ui, (picker, width): (Picker, f32)| {
        let width = width - PICKER_GAP;
        match picker
        {
            Picker::Region =>
            {
                let picker = NamePicker { id: "completion_region", width, any: "Everywhere", before: "" };
                let shown = picker.show(ui, region, &offered.regions);
                shown.explained(hints::completion::REGION.now(region.as_deref().unwrap_or(picker.any)));
            }
            Picker::Character =>
            {
                let picker = NamePicker { id: "completion_character", width, any: "As anyone", before: "As " };
                let shown = picker.show(ui, character, &offered.characters);
                shown.explained(hints::completion::CHARACTER.now(character.as_deref().unwrap_or(picker.any)));
            }
            Picker::Grouping => grouping_picker(ui, grouping, offered, width),
        }
    };
    let is_by_story = before.1 == ChecklistGrouping::Story;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = PICKER_GAP;
        search_field(ui, search, beside.iter().map(|(_, width)| return width).sum());
        for picker in &beside
        {
            show(ui, *picker);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let [close, open] = foldable.hints();
            let offers = [
                (Icon::Export, &hints::completion::EXPORT, ControlClick::Export),
                (Icon::CloseAll, close, ControlClick::CloseAll),
                (Icon::OpenAll, open, ControlClick::OpenAll),
            ];
            for (icon, hint, click) in offers.into_iter().filter(|(_, _, click)| return foldable != Foldable::Nothing || *click == ControlClick::Export)
            {
                if icon_button(ui, icon, hint).clicked()
                {
                    clicked = Some(click);
                }
            }
            // The parts of the story follow each other, whatever is left of them.
            if foldable != Foldable::Nothing && !is_by_story
            {
                order_menu(ui, order, offered.orders());
            }
        });
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let chosen = *filter;
        let mut is_ending_asked = false;
        let mut offer = |ui: &mut egui::Ui, own: ChecklistFilter, hint: &'static Hint| {
            let count = counts.of(own);
            choice(ui, filter, own, hint.name, Some(count)).explained(hint.now(things_in_words(count)));
        };
        offer(ui, ChecklistFilter::ToDo, &hints::completion::TO_DO);
        if offered.has_story
        {
            offer(ui, ChecklistFilter::Now, &hints::completion::CAN_DO_NOW);
            let seldom = [(ChecklistFilter::Ending, &hints::completion::ENDING), (ChecklistFilter::Missed, &hints::completion::MISSED)];
            for ((own, hint), has_some) in seldom.into_iter().zip(offered.has_ending_and_missed)
            {
                if own == ChecklistFilter::Ending && (has_some || chosen == own)
                {
                    // It looks like the warning that it is.
                    let count = counts.of(own);
                    let chip = Chip::new(hint.name, chosen == own).icon(Icon::Warning).count(thousands(count)).warning();
                    is_ending_asked = chip.show(ui).explained(hint.now(things_in_words(count))).clicked();
                }
                else if has_some || chosen == own
                {
                    offer(ui, own, hint);
                }
            }
        }
        offer(ui, ChecklistFilter::Done, &hints::completion::DONE);
        offer(ui, ChecklistFilter::All, &hints::completion::EVERYTHING);
        if is_ending_asked
        {
            *filter = ChecklistFilter::Ending;
        }
        if offered.tells_needed
        {
            ui.add_space(6.0);
            let hint = &hints::completion::COUNTED_ONLY;
            let chip = Chip::new(hint.name, *counted_only).or_shorter("Only what counts").icon(Icon::Flag).show(ui);
            let now = if *counted_only { "Extra content is left out" } else { "Extra content is listed and counted too" };
            if chip.explained(hint.now(now)).clicked()
            {
                *counted_only = !*counted_only;
            }
        }
        // On a narrow page they would lie under the buttons beside the search.
        for (picker, [usual, _]) in below
        {
            show(ui, (*picker, *usual));
        }
    });
    keep_apart(&before, region, grouping);
    return clicked;
}

/// How many things a filter lets through.
fn things_in_words(count: usize) -> String
{
    return match count
    {
        0 => "Nothing".to_string(),
        1 => "1 thing".to_string(),
        count => format!("{} things", thousands(count)),
    };
}

/// What is picked in a box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Picker
{
    Region,
    Character,
    Grouping,
}

/// How many of the pickers, which are so wide, stand between the search and the buttons, and
/// whether they do so only with the second of their widths and beside a narrow search.
fn beside_search(row: f32, pickers: &[[f32; 2]]) -> (usize, bool)
{
    let count = |search: f32, width_of: fn(&[f32; 2]) -> f32| {
        let mut left = row - search - SEARCH_MARGINS - ICONS_WIDTH;
        let have_room = pickers.iter().take_while(|widths| {
            left -= width_of(widths);
            return left >= 0.0;
        });
        return have_room.count();
    };
    let (usual, tight) = (count(EASY_SEARCH, |[usual, _]| return *usual), count(NARROWEST_SEARCH, |[_, tight]| return *tight));
    return (tight, tight > usual);
}

/// Which of the cards stand first. The icon is lit up while that is not as usual.
fn order_menu(ui: &mut egui::Ui, order: &mut CardOrder, offered: impl Iterator<Item = CardOrder>)
{
    let button = egui::Button::new("").frame(false).min_size(egui::Vec2::splat(ICON_BUTTON_SIDE));
    let menu = egui::menu::menu_custom_button(ui, button, |ui| {
        ui.set_min_width(200.0);
        let hint = &hints::completion::ORDER;
        ui.weak("Which cards stand first").explained(hint.named("Which cards stand first").now(order_hint(*order).name));
        for own in offered
        {
            let hint = order_hint(own);
            if ui.selectable_label(*order == own, hint.name).explained(hint).clicked()
            {
                *order = own;
                ui.close_menu();
            }
        }
    });
    let button = menu.response;
    let colors = colors(ui);
    let ink = match *order
    {
        CardOrder::Game if button.hovered() || button.has_focus() => colors.text,
        CardOrder::Game => colors.muted,
        _ => colors.accent,
    };
    Icon::Order.paint(ui.painter(), button.rect.center(), ICON_SIDE, ink);
    button.explained(hints::completion::ORDER.now(order_hint(*order).name));
}

/// What an order does, under the words of its line in the menu.
fn order_hint(order: CardOrder) -> &'static Hint
{
    return match order
    {
        CardOrder::Game => &hints::completion::ORDER_USUAL,
        CardOrder::MostNow => &hints::completion::ORDER_MOST_NOW,
        CardOrder::NearlyDone => &hints::completion::ORDER_NEARLY_DONE,
        CardOrder::Nearest => &hints::completion::ORDER_NEAREST,
        CardOrder::MostToGain => &hints::completion::ORDER_MOST_TO_GAIN,
        CardOrder::Name => &hints::completion::ORDER_BY_NAME,
    };
}

/// All regions beside each other and one region alone exclude each other: what
/// was chosen last holds.
fn keep_apart(before: &(Option<String>, ChecklistGrouping), region: &mut Option<String>, grouping: &mut ChecklistGrouping)
{
    if *grouping != ChecklistGrouping::Region || region.is_none()
    {
        return;
    }
    if before.1 == ChecklistGrouping::Region && before.0 != *region
    {
        *grouping = ChecklistGrouping::Category;
    }
    else
    {
        *region = None;
    }
}

/// The search, which leaves the room that others have `taken`. Ctrl+F gives it
/// the keyboard, and Escape empties it.
fn search_field(ui: &mut egui::Ui, search: &mut String, taken: f32)
{
    let width = (ui.available_width() - ICONS_WIDTH - taken - SEARCH_MARGINS).clamp(NARROWEST_SEARCH, WIDEST_SEARCH);
    let said = Said::from(&hints::completion::SEARCH);
    let said = match width
    {
        width if width < USUAL_SEARCH => said.named("Search"),
        width if width < WIDE_SEARCH => said.named("Search the checklist"),
        _ => said,
    };
    let field = egui::TextEdit::singleline(search)
        .desired_width(width)
        .margin(egui::Margin { left: 32, right: 32, top: 6, bottom: 6 })
        .hint_text(said.name());
    let field = ui.add(field).explained(said);
    let ink = colors(ui).muted;
    Icon::Search.paint(ui.painter(), egui::pos2(field.rect.left() - 15.0, field.rect.center().y), 15.0, ink);
    let (is_asked, is_escaped) = ui.input_mut(|input| {
        return (input.consume_key(egui::Modifiers::COMMAND, Key::F), input.key_pressed(Key::Escape));
    });
    if is_asked
    {
        field.request_focus();
    }
    // The field gives the keyboard back on Escape in the same frame.
    if is_escaped && (field.has_focus() || field.lost_focus())
    {
        search.clear();
    }
    if search.is_empty()
    {
        return;
    }
    let close = egui::Rect::from_center_size(egui::pos2(field.rect.right() + 16.0, field.rect.center().y), egui::Vec2::splat(28.0));
    // A child of its own, which moves nothing that stands beside the field.
    let mut over_field = ui.new_child(egui::UiBuilder::new().max_rect(close));
    if icon_button(&mut over_field, Icon::Close, &hints::window::EMPTY_SEARCH).clicked()
    {
        search.clear();
    }
}

/// How the items are put together, under the words of its box.
fn grouping_hint(grouping: ChecklistGrouping) -> &'static Hint
{
    return match grouping
    {
        ChecklistGrouping::Category => &hints::completion::BY_CATEGORY,
        ChecklistGrouping::Story => &hints::completion::BY_STORY,
        ChecklistGrouping::Person => &hints::completion::BY_PERSON,
        ChecklistGrouping::Region => &hints::completion::BY_REGION,
        ChecklistGrouping::Area => &hints::completion::BY_DISTRICT,
        ChecklistGrouping::Nearest => &hints::completion::BY_DISTANCE,
    };
}

/// The box that says how the items are put together. By place needs the game's files.
fn grouping_picker(ui: &mut egui::Ui, chosen: &mut ChecklistGrouping, offered: &Offered<'_>, width: f32)
{
    // What was chosen in another game may not be there in this one.
    let before = offered.grouping_to_show(*chosen).unwrap_or(*chosen);
    let mut shown = before;
    let room = vec2(width, ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(room, egui::Layout::left_to_right(egui::Align::Center), |ui| {
        let list = picker("completion_grouping").selected_text(grouping_hint(before).name).width(width).truncate();
        let shown = list.show_ui(ui, |ui| {
            ui.set_min_width(GROUPING_WIDTHS[0]);
            ui.spacing_mut().item_spacing.y = 1.0;
            grouping_choice(ui, &mut shown, offered);
        });
        shown.response.explained(hints::completion::GROUPING.now(grouping_hint(before).name));
    });
    if offered.is_placing
    {
        ui.spinner().explained(&hints::completion::PLACING);
    }
    if shown != before
    {
        *chosen = shown;
    }
}

/// The ways that this game and this save have, one under the other.
fn grouping_choice(ui: &mut egui::Ui, shown: &mut ChecklistGrouping, offered: &Offered<'_>)
{
    // One that cannot be chosen says why not.
    let mut offer = |ui: &mut egui::Ui, grouping: ChecklistGrouping, why_not: &str| {
        let hint = grouping_hint(grouping);
        let row = ui.add_enabled_ui(why_not.is_empty(), |ui| return counted_row(ui, hint.name, None, *shown == grouping)).inner;
        if row.explained(hint.refused(why_not)).clicked()
        {
            *shown = grouping;
        }
    };
    let refused = |is_offered: bool, why_not: &'static str| {
        return match (is_offered, offered.is_placing)
        {
            (true, _) => "",
            (false, true) => "The places are still being read from the game's files",
            (false, false) => why_not,
        };
    };
    offer(ui, ChecklistGrouping::Category, "");
    if offered.has_story
    {
        offer(ui, ChecklistGrouping::Story, "");
    }
    if offered.has_people
    {
        offer(ui, ChecklistGrouping::Person, "");
    }
    if offered.has_wide_regions && !offered.regions.is_empty()
    {
        offer(ui, ChecklistGrouping::Region, "");
    }
    offer(ui, ChecklistGrouping::Area, refused(offered.has_places, "The game's files give no places for this checklist"));
    offer(ui, ChecklistGrouping::Nearest, refused(offered.has_player, "This save does not say where the player is"));
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn one_region_and_all_of_them_beside_each_other_are_not_shown_at_once()
    {
        let (harbour, by_region) = (Some("Harbour".to_string()), ChecklistGrouping::Region);
        let after = |before: (Option<String>, ChecklistGrouping), mut region: Option<String>, mut grouping: ChecklistGrouping| {
            keep_apart(&before, &mut region, &mut grouping);
            return (region, grouping);
        };
        let picked = after((None, by_region), harbour.clone(), by_region);
        assert_eq!(picked, (harbour.clone(), ChecklistGrouping::Category), "a region was picked over the table");
        let table = after((harbour.clone(), ChecklistGrouping::Story), harbour.clone(), by_region);
        assert_eq!(table, (None, by_region), "the table was asked for in a region");
        let story = after((harbour.clone(), ChecklistGrouping::Category), harbour.clone(), ChecklistGrouping::Story);
        assert_eq!(story, (harbour, ChecklistGrouping::Story));
    }

    #[test]
    fn the_pickers_leave_the_line_of_the_search_before_they_lie_under_its_buttons()
    {
        let all = [REGION_WIDTHS, CHARACTER_WIDTHS, GROUPING_WIDTHS];
        assert_eq!(beside_search(1000.0, &all), (3, false));
        assert_eq!(beside_search(860.0, &all), (3, true), "narrower ones, rather than one in a line of its own");
        assert_eq!(beside_search(660.0, &all), (2, true), "in a small window the last one stands with the filters");
        assert_eq!(beside_search(600.0, &all), (1, false));
        assert_eq!(beside_search(660.0, &[GROUPING_WIDTHS]), (1, false));
        assert_eq!(beside_search(665.0, &[REGION_WIDTHS, GROUPING_WIDTHS]), (2, true), "a short search, rather than a line for one picker");
        assert_eq!(beside_search(400.0, &all), (0, false));
    }

    #[test]
    fn a_click_in_the_box_puts_the_items_together_in_another_way()
    {
        let offered = Offered {
            has_places: true,
            has_player: false,
            is_placing: false,
            tells_needed: false,
            has_gains: false,
            has_story: true,
            has_ending_and_missed: [true, false],
            has_people: false,
            regions: Vec::new(),
            characters: Vec::new(),
            has_wide_regions: false,
        };
        let context = egui::Context::default();
        let mut grouping = ChecklistGrouping::Category;
        // A menu that has just opened finds its size first.
        let mut frame = |grouping: &mut ChecklistGrouping, events: Vec<egui::Event>| -> Vec<(String, egui::Rect)> {
            let output = context.run(egui::RawInput { events, ..Default::default() }, |context| {
                egui::CentralPanel::default().show(context, |ui| grouping_picker(ui, grouping, &offered, GROUPING_WIDTHS[0]));
            });
            return output.shapes.into_iter().filter_map(|shape| {
                return if let egui::Shape::Text(text) = shape.shape { Some((text.galley.text().to_string(), text.visual_bounding_rect())) } else { None };
            }).collect();
        };
        let mut click = |grouping: &mut ChecklistGrouping, words: &str| -> Vec<String> {
            for _ in 0..3
            {
                let _ = frame(grouping, Vec::new());
            }
            let at = frame(grouping, Vec::new()).into_iter().rev().find(|(text, _)| return text == words).expect("the words are there").1.center();
            for pressed in [true, false]
            {
                let press = egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
                let _ = frame(grouping, vec![egui::Event::PointerMoved(at), press]);
            }
            let _ = frame(grouping, Vec::new());
            return frame(grouping, Vec::new()).into_iter().map(|(text, _)| return text).collect();
        };
        let offers = click(&mut grouping, "By category");
        assert!(["By part of the story", "By district", "By distance"].iter().all(|words| return offers.iter().any(|text| return text == words)), "{offers:?}");
        assert!(!offers.iter().any(|text| return text == "By who gives it" || text == "By region"), "this game does not tell: {offers:?}");
        let told = click(&mut grouping, "By district");
        assert_eq!(grouping, ChecklistGrouping::Area);
        assert_eq!(told, ["By district"], "the box is closed and says so");
        click(&mut grouping, "By district");
        click(&mut grouping, "By distance");
        assert_eq!(grouping, ChecklistGrouping::Area, "the save does not say where the player is");
    }

    /// One frame of the search field with these keys pressed.
    fn frame(context: &egui::Context, search: &mut String, keys: &[(Key, egui::Modifiers)])
    {
        let events = keys.iter().map(|(key, modifiers)| {
            return egui::Event::Key { key: *key, physical_key: None, pressed: true, repeat: false, modifiers: *modifiers };
        });
        let modifiers = keys.first().map(|(_, modifiers)| return *modifiers).unwrap_or_default();
        let input = egui::RawInput { events: events.collect(), modifiers, ..Default::default() };
        let _ = context.run(input, |context| {
            egui::CentralPanel::default().show(context, |ui| search_field(ui, search, 0.0));
        });
    }

    #[test]
    fn a_click_in_the_menu_puts_the_cards_in_another_order()
    {
        let context = egui::Context::default();
        let mut order = CardOrder::Name;
        let mut button = egui::Rect::NOTHING;
        let mut click = |order: &mut CardOrder, at: Option<egui::Pos2>| {
            for pressed in [true, false]
            {
                let events = at.map(|pos| {
                    let press = egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
                    return vec![egui::Event::PointerMoved(pos), press];
                });
                let _ = context.run(egui::RawInput { events: events.unwrap_or_default(), ..Default::default() }, |context| {
                    egui::CentralPanel::default().show(context, |ui| {
                        button = ui.scope(|ui| order_menu(ui, order, CardOrder::ALL.into_iter())).response.rect;
                    });
                });
            }
            return button;
        };
        let button = click(&mut order, None);
        click(&mut order, Some(button.center()));
        assert_eq!(order, CardOrder::Name, "the menu only opens");
        click(&mut order, None);
        // Down the menu: past its heading, the first line is the usual order.
        for step in 5..20_u8
        {
            click(&mut order, Some(egui::pos2(button.left() + 24.0, button.bottom() + f32::from(step) * 4.0)));
            if order != CardOrder::Name
            {
                break;
            }
        }
        assert_eq!(order, CardOrder::Game);
    }

    #[test]
    fn the_keyboard_reaches_the_search_and_empties_it()
    {
        let context = egui::Context::default();
        let mut search = "harbour".to_string();
        frame(&context, &mut search, &[]);
        frame(&context, &mut search, &[(Key::Escape, egui::Modifiers::NONE)]);
        assert_eq!(search, "harbour", "Escape belongs to whatever has the keyboard");
        frame(&context, &mut search, &[(Key::F, egui::Modifiers::COMMAND)]);
        assert!(context.memory(|memory| return memory.focused().is_some()), "Ctrl+F goes to the search");
        frame(&context, &mut search, &[(Key::Escape, egui::Modifiers::NONE)]);
        assert_eq!(search, "");
    }
}
