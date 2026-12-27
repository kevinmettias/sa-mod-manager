//! The line that says what the checklist lists: the search, the filters and how
//! the items are put together.

use eframe::egui::{self, Key};
use super::super::super::window::{Checklist, ChecklistFilter, ChecklistGrouping};
use super::super::chips::{Chip, choice};
use super::super::icons::{Icon, icon_button};
use super::super::super::theme::colors;
use super::listing::FilterCounts;

/// The search takes what the other controls leave it, between these widths.
const NARROWEST_SEARCH: f32 = 200.0;
const WIDEST_SEARCH: f32 = 420.0;

/// What was clicked beside the filters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ControlClick
{
    OpenAll,
    CloseAll,
    Export,
}

/// What the user sets here.
pub(super) struct ViewSettings<'a>
{
    pub(super) search: &'a mut String,
    pub(super) filter: &'a mut ChecklistFilter,
    pub(super) grouping: &'a mut ChecklistGrouping,
    pub(super) counted_only: &'a mut bool,
}

/// What the controls have to know besides their own settings.
pub(super) struct Offered
{
    pub(super) has_places: bool,
    pub(super) has_player: bool,
    pub(super) is_placing: bool,
    /// The package says what the game's own 100% needs.
    pub(super) tells_needed: bool,
    /// The package says when the items can be done.
    pub(super) has_story: bool,
    /// Whether the package says who gives something.
    pub(super) has_people: bool,
}

impl Offered
{
    pub(super) fn by(checklist: &Checklist, is_placing: bool) -> Self
    {
        return Self {
            has_places: !checklist.places.is_empty(),
            has_player: !checklist.players.is_empty(),
            is_placing,
            tells_needed: checklist.data.progress.tells_needed(),
            has_story: checklist.report.story.is_some(),
            has_people: checklist.report.story.as_ref().is_some_and(|story| return !story.people().is_empty()),
        };
    }
}

pub(super) fn controls(ui: &mut egui::Ui, view: ViewSettings<'_>, offered: &Offered, counts: &FilterCounts) -> Option<ControlClick>
{
    let mut clicked = None;
    let ViewSettings { search, filter, grouping, counted_only } = view;
    ui.horizontal(|ui| {
        search_field(ui, search);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            for (icon, hint, click) in [
                (Icon::Export, "Export: write what is listed now to a page to tick on a phone, a text or a table", ControlClick::Export),
                (Icon::CloseAll, "Close every group", ControlClick::CloseAll),
                (Icon::OpenAll, "Open every group", ControlClick::OpenAll),
            ]
            {
                if icon_button(ui, icon, hint).clicked()
                {
                    clicked = Some(click);
                }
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
            let chip = Chip::new("Only what the game counts", *counted_only).icon(Icon::Flag).show(ui);
            if chip.on_hover_text("Leave out the extra content that the game's own 100% does not need").clicked()
            {
                *counted_only = !*counted_only;
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.label(egui::RichText::new("Grouped by").color(colors(ui).muted));
        grouping_choice(ui, grouping, offered);
    });
    return clicked;
}

/// The search. Ctrl+F gives it the keyboard, and Escape empties it.
fn search_field(ui: &mut egui::Ui, search: &mut String)
{
    let width = (ui.available_width() - 120.0).clamp(NARROWEST_SEARCH, WIDEST_SEARCH);
    let field = egui::TextEdit::singleline(search)
        .desired_width(width)
        .margin(egui::Margin { left: 32, right: 32, top: 6, bottom: 6 })
        .hint_text("Search items, categories and districts");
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
    let empty = ui.allocate_new_ui(egui::UiBuilder::new().max_rect(close), |ui| return icon_button(ui, Icon::Close, "Empty the search"));
    if empty.inner.clicked()
    {
        search.clear();
    }
}

/// How the items are put together. By place needs the game's files.
fn grouping_choice(ui: &mut egui::Ui, choice_of: &mut ChecklistGrouping, offered: &Offered)
{
    let mut offer = |ui: &mut egui::Ui, is_offered: bool, grouping: ChecklistGrouping, text: &str| {
        return ui.add_enabled_ui(is_offered, |ui| return choice(ui, choice_of, grouping, text, None)).inner;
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
    offer(ui, offered.has_places, ChecklistGrouping::Area, "District")
        .on_disabled_hover_text("The game's files give no places for this checklist");
    offer(ui, offered.has_player, ChecklistGrouping::Nearest, "Distance")
        .on_hover_text("Starting from where you saved")
        .on_disabled_hover_text("This save does not say where the player is");
    if offered.is_placing
    {
        ui.spinner().on_hover_text("Reading from the game's files where the items are");
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// One frame of the search field with these keys pressed.
    fn frame(context: &egui::Context, search: &mut String, keys: &[(Key, egui::Modifiers)])
    {
        let events = keys.iter().map(|(key, modifiers)| {
            return egui::Event::Key { key: *key, physical_key: None, pressed: true, repeat: false, modifiers: *modifiers };
        });
        let modifiers = keys.first().map(|(_, modifiers)| return *modifiers).unwrap_or_default();
        let input = egui::RawInput { events: events.collect(), modifiers, ..Default::default() };
        let _ = context.run(input, |context| {
            egui::CentralPanel::default().show(context, |ui| search_field(ui, search));
        });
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
