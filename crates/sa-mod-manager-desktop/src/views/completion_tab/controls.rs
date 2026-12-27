//! The line that says what the checklist lists: the search, the filters and how
//! the items are put together.

use eframe::egui::{self, Key};
use super::super::super::window::{Checklist, ChecklistFilter, ChecklistGrouping};
use super::super::WIDE_FIELD_WIDTH;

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
        };
    }
}

pub(super) fn controls(ui: &mut egui::Ui, view: ViewSettings<'_>, offered: &Offered) -> Option<ControlClick>
{
    let mut clicked = None;
    ui.horizontal_wrapped(|ui| {
        // A name that does not fit goes to the next line as a whole.
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        search_field(ui, view.search);
        ui.selectable_value(view.filter, ChecklistFilter::ToDo, "To do");
        if offered.has_story
        {
            ui.selectable_value(view.filter, ChecklistFilter::Now, "Can do now")
                .on_hover_text("What is left and can be done at this point of the story");
            ui.selectable_value(view.filter, ChecklistFilter::Ending, "Ending")
                .on_hover_text("What can be done now and no longer later in the story");
            ui.selectable_value(view.filter, ChecklistFilter::Missed, "Missed")
                .on_hover_text("What can no longer be done in this save");
        }
        ui.selectable_value(view.filter, ChecklistFilter::All, "Everything");
        ui.selectable_value(view.filter, ChecklistFilter::Done, "Done");
        if offered.tells_needed
        {
            ui.separator();
            ui.toggle_value(view.counted_only, "Only what the game counts")
                .on_hover_text("Leave out the extra content that the game's own 100% does not need");
        }
        ui.separator();
        grouping_choice(ui, view.grouping, offered);
        ui.separator();
        for (text, hint, click) in [
            ("Open all", "Show the items of every group", ControlClick::OpenAll),
            ("Close all", "Show the groups alone", ControlClick::CloseAll),
            ("Export…", "Write what is listed now to a page to tick on a phone, a text or a table", ControlClick::Export),
        ]
        {
            if ui.button(text).on_hover_text(hint).clicked()
            {
                clicked = Some(click);
            }
        }
    });
    return clicked;
}

/// The search. Ctrl+F gives it the keyboard, and Escape empties it.
fn search_field(ui: &mut egui::Ui, search: &mut String)
{
    let field = ui
        .add(
            egui::TextEdit::singleline(search)
                .desired_width(WIDE_FIELD_WIDTH)
                .hint_text("Search items, categories and districts"),
        )
        .on_hover_text("Ctrl+F searches, Escape shows everything again");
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
    if !search.is_empty() && ui.small_button("✖").on_hover_text("Empty the search").clicked()
    {
        search.clear();
    }
}

/// How the items are put together. By place needs the game's files.
fn grouping_choice(ui: &mut egui::Ui, choice: &mut ChecklistGrouping, offered: &Offered)
{
    // Each stands in the line itself: a part of its own would not wrap with it.
    let mut offer = |ui: &mut egui::Ui, is_offered: bool, grouping: ChecklistGrouping, text: &str| {
        let label = ui.add_enabled(is_offered, egui::SelectableLabel::new(*choice == grouping, text));
        if label.clicked()
        {
            *choice = grouping;
        }
        return label;
    };
    offer(ui, true, ChecklistGrouping::Category, "By category");
    if offered.has_story
    {
        offer(ui, true, ChecklistGrouping::Story, "By story part")
            .on_hover_text("Each item under the part of the story in which it can first be done");
    }
    offer(ui, offered.has_places, ChecklistGrouping::Area, "By district")
        .on_disabled_hover_text("The game's files give no places for this checklist");
    offer(ui, offered.has_player, ChecklistGrouping::Nearest, "Nearest first")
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
