//! The line that says what the checklist lists: the search, the filters and how
//! the items are put together.

use eframe::egui::{self, Key, vec2};
use super::super::super::window::{CardOrder, Checklist, ChecklistFilter, ChecklistGrouping};
use super::super::chips::{Chip, NamePicker, choice};
use super::super::icons::{ICON_BUTTON_SIDE, ICON_SIDE, Icon, icon_button};
use super::super::super::theme::colors;
use super::listing::{FilterCounts, character_figures, grouping_to_show};
use crate::capabilities::world_map::regions::Tally;
use std::collections::BTreeSet;

/// The search takes what the other controls leave it, between these widths.
const NARROWEST_SEARCH: f32 = 200.0;
const WIDEST_SEARCH: f32 = 420.0;

/// What the field takes beside the width of its text: the glass, the cross, and
/// the gap to what stands next to it.
const SEARCH_MARGINS: f32 = 76.0;

/// What the picker of the region and the icons beside the search take.
const REGION_WIDTH: f32 = 170.0;
const CHARACTER_WIDTH: f32 = 150.0;
const ICONS_WIDTH: f32 = 156.0;

/// From this width on the search has the room to say all that it looks through.
const WIDE_SEARCH: f32 = 265.0;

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
    fn hints(self) -> [&'static str; 2]
    {
        return match self
        {
            Self::Nothing | Self::Groups => ["Close every group", "Open every group"],
            Self::GroupsAndRegions =>
            [
                "Close every district. A second click folds the regions away",
                "Show the districts of every region. A second click opens each district",
            ],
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
        return Self {
            has_places: !checklist.places.is_empty(),
            has_player: !checklist.players.is_empty(),
            is_placing,
            tells_needed: checklist.data.progress.tells_needed(),
            has_gains: checklist.data.progress.game_gains(&checklist.report).iter().any(Option::is_some),
            has_story: checklist.report.story.is_some(),
            has_people: checklist.report.story.as_ref().is_some_and(|story| return !story.people().is_empty()),
            has_wide_regions: are_wide(checklist, regions.len()),
            regions: if regions.len() > 1 { regions } else { Vec::new() },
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
    let region_width = if offered.regions.is_empty() { 0.0 } else { REGION_WIDTH };
    let character_width = if offered.characters.is_empty() { 0.0 } else { CHARACTER_WIDTH };
    let fits = has_room_beside_search(ui.available_width(), region_width + character_width);
    let mut pickers = |ui: &mut egui::Ui| {
        let height = ui.spacing().interact_size.y;
        if !offered.regions.is_empty()
        {
            let picker = NamePicker { id: "completion_region", width: REGION_WIDTH - 20.0, any: "Everywhere", before: "" };
            ui.allocate_ui(vec2(REGION_WIDTH - 20.0, height), |ui| {
                picker.show(ui, region, &offered.regions).on_hover_text("List and count only what lies in one city or region");
            });
        }
        if !offered.characters.is_empty()
        {
            let picker = NamePicker { id: "completion_character", width: CHARACTER_WIDTH - 20.0, any: "Any character", before: "" };
            ui.allocate_ui(vec2(CHARACTER_WIDTH - 20.0, height), |ui| {
                picker.show(ui, character, &offered.characters).on_hover_text("List and count only what this character can do");
            });
        }
    };
    ui.horizontal(|ui| {
        search_field(ui, search, if fits { region_width + character_width } else { 0.0 });
        if fits
        {
            pickers(ui);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let [close, open] = foldable.hints();
            let offers = [
                (Icon::Export, "Export: write what is listed now to a page to tick on a phone, a text or a table", ControlClick::Export),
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
            if foldable != Foldable::Nothing && *grouping != ChecklistGrouping::Story
            {
                order_menu(ui, order, offered.orders());
            }
        });
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let mut offer = |ui: &mut egui::Ui, own: ChecklistFilter, text: &str| {
            return choice(ui, filter, own, text, Some(counts.of(own)));
        };
        offer(ui, ChecklistFilter::ToDo, "To do");
        if offered.has_story
        {
            offer(ui, ChecklistFilter::Now, "Can do now").on_hover_text("What is left and can be done at this point of the story");
            offer(ui, ChecklistFilter::Ending, "Ending").on_hover_text("What can be done now and no longer later in the story");
            offer(ui, ChecklistFilter::Missed, "Missed").on_hover_text("What can no longer be done in this save");
        }
        offer(ui, ChecklistFilter::Done, "Done");
        offer(ui, ChecklistFilter::All, "Everything");
        if offered.tells_needed
        {
            ui.add_space(6.0);
            let chip = Chip::new("Only what the game counts", *counted_only).or_shorter("Only what counts").icon(Icon::Flag).show(ui);
            if chip.on_hover_text("Leave out the extra content that the game's own 100% does not need").clicked()
            {
                *counted_only = !*counted_only;
            }
        }
        // On a narrow page they would lie under the buttons beside the search.
        if !fits
        {
            pickers(ui);
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.label(egui::RichText::new("Grouped by").color(colors(ui).muted));
        grouping_choice(ui, grouping, offered);
    });
    keep_apart(&before, region, grouping);
    return clicked;
}

/// Whether pickers of this width stand between the search, at its narrowest, and the buttons.
fn has_room_beside_search(row: f32, pickers: f32) -> bool
{
    return NARROWEST_SEARCH + SEARCH_MARGINS + pickers + ICONS_WIDTH <= row;
}

/// Which of the cards stand first. The icon is lit up while that is not as usual.
fn order_menu(ui: &mut egui::Ui, order: &mut CardOrder, offered: impl Iterator<Item = CardOrder>)
{
    let button = egui::Button::new("").frame(false).min_size(egui::Vec2::splat(ICON_BUTTON_SIDE));
    let menu = egui::menu::menu_custom_button(ui, button, |ui| {
        ui.set_min_width(200.0);
        ui.weak("Which cards stand first");
        for own in offered
        {
            if ui.selectable_label(*order == own, order_in_words(own)).clicked()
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
    button.on_hover_text(format!("Which cards stand first: {}", order_in_words(*order).to_lowercase()));
}

fn order_in_words(order: CardOrder) -> &'static str
{
    return match order
    {
        CardOrder::Game => "The usual order",
        CardOrder::MostNow => "Most to do now",
        CardOrder::NearlyDone => "Nearest to complete",
        CardOrder::Nearest => "Nearest to you",
        CardOrder::MostToGain => "Adds the most to the game's percentage",
        CardOrder::Name => "By name",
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
    let field = egui::TextEdit::singleline(search)
        .desired_width(width)
        .margin(egui::Margin { left: 32, right: 32, top: 6, bottom: 6 })
        .hint_text(if width < WIDE_SEARCH { "Search the checklist" } else { "Search items, categories and districts" });
    let field = ui.add(field).on_hover_text("Ctrl+F searches, Escape shows everything again");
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
    if icon_button(&mut over_field, Icon::Close, "Empty the search").clicked()
    {
        search.clear();
    }
}

/// How the items are put together. By place needs the game's files.
fn grouping_choice(ui: &mut egui::Ui, chosen: &mut ChecklistGrouping, offered: &Offered<'_>)
{
    // What was chosen in another game may not be there in this one.
    let before = offered.grouping_to_show(*chosen).unwrap_or(*chosen);
    let mut shown = before;
    let mut offer = |ui: &mut egui::Ui, is_offered: bool, grouping: ChecklistGrouping, text: &str| {
        return ui.add_enabled_ui(is_offered, |ui| return choice(ui, &mut shown, grouping, text, None)).inner;
    };
    offer(ui, true, ChecklistGrouping::Category, "Category");
    if offered.has_story
    {
        offer(ui, true, ChecklistGrouping::Story, "Part of the story")
            .on_hover_text("Each item under the part of the story in which it can first be done");
    }
    if offered.has_people
    {
        offer(ui, true, ChecklistGrouping::Person, "Given by").on_hover_text("The missions of each person together");
    }
    if offered.has_wide_regions && !offered.regions.is_empty()
    {
        offer(ui, true, ChecklistGrouping::Region, "Region").on_hover_text("What is done in each city and region, category by category");
    }
    offer(ui, offered.has_places, ChecklistGrouping::Area, "District")
        .on_disabled_hover_text("The game's files give no places for this checklist");
    offer(ui, offered.has_player, ChecklistGrouping::Nearest, "Distance")
        .on_hover_text("Starting from where you are while the game runs, or else from where you saved")
        .on_disabled_hover_text("This save does not say where the player is");
    if offered.is_placing
    {
        ui.spinner().on_hover_text("Reading from the game's files where the items are");
    }
    if shown != before
    {
        *chosen = shown;
    }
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
        assert!(has_room_beside_search(1000.0, REGION_WIDTH + CHARACTER_WIDTH));
        assert!(!has_room_beside_search(660.0, REGION_WIDTH + CHARACTER_WIDTH), "in a small window of a game with characters");
        assert!(has_room_beside_search(660.0, REGION_WIDTH));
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
