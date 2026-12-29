//! The sheet of the Save Editor: which save is open, what is looked at, and
//! what the user has to know before going on.

use eframe::egui::{self, Align, Layout, Margin, Sense, Stroke, vec2};
use super::super::super::window::{SaveEditorState, SaveEditorTab, SaveTitle, SaveTitles};
use super::super::chips::choice;
use super::super::compact_text::as_sentence;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{ICON_SIDE, Icon, Weight, labeled_button};
use super::super::page_parts::{notice, notice_with, text_field, titled_card, told};
use super::super::save_picker::{MENU_WIDTH, SaveToOpen, saves_to_open_lines};
use super::super::save_questions::protection_chip;
use super::super::sheet::{Mark, SHEET_MARGIN, Sheet, sheet_strip};
use super::super::local_datetime;
use super::compare_tab::save_editor_compare_tab;
use super::named_values::save_editor_named_values;
use super::save_bar::{changes, save_editor_save_bar, save_editor_warnings};
use super::{
    SaveEditorAction, save_editor_controls, save_editor_new_address, save_editor_preset, save_editor_raw_tab, save_editor_rows,
};
use crate::theme::{self, colors};
use crate::typed_path::typed_path;
use std::path::{Path, PathBuf};

/// How large the window opens: this share of the screen, but no smaller than the first size
/// where the screen has room for it, and no larger than the second.
const SHARE_OF_SCREEN: egui::Vec2 = vec2(0.78, 0.86);
const SHEET_SIZES: [egui::Vec2; 2] = [vec2(1060.0, 760.0), vec2(1620.0, 1240.0)];
const FOOT_HEIGHT: f32 = 30.0;
/// The pages, the protection and the tools with the longest words on their buttons.
const LEAST_FOR_ONE_LINE: f32 = 900.0;
const PATH_WIDTH: f32 = 420.0;
/// The notes of one write scroll beyond this height.
const NOTES_HEIGHT: f32 = 110.0;

fn size_on(screen: egui::Vec2) -> egui::Vec2
{
    let [least, most] = SHEET_SIZES;
    return vec2(screen.x * SHARE_OF_SCREEN.x, screen.y * SHARE_OF_SCREEN.y).clamp(least, most);
}

/// Names the window, and with it the layer it is drawn in.
pub(super) fn window_id() -> egui::Id
{
    return egui::Id::new("save_editor_window");
}

/// What the window knows beside what is open in the editor.
pub(in crate::views) struct Beside<'a>
{
    /// What the game calls the open save.
    pub(in crate::views) title: Option<&'a SaveTitle>,
    /// The saves of the game, to open one of them.
    pub(in crate::views) saves: &'a [SaveToOpen],
    /// What the game calls each save, for those to compare with.
    pub(in crate::views) titles: &'a SaveTitles,
}

pub(in crate::views) fn save_editor_draw_window(
    ctx: &egui::Context,
    editor: &mut SaveEditorState,
    beside: &Beside<'_>,
    open_window: &mut bool,
    action: &mut Option<SaveEditorAction>,
)
{
    let place = editor.loaded.as_ref().map_or_else(|| return "No save is open".to_string(), |loaded| {
        let known = beside.title.map(|title| return [title.line(), title.played.clone()]).unwrap_or_default();
        let parts: Vec<String> = known.into_iter().flatten().chain([loaded.place.in_short()]).collect();
        return parts.join("  ·  ");
    });
    let sheet = Sheet {
        id: window_id(),
        mark: Mark::Icon(Icon::Edit),
        title: "Save editor",
        told: &place,
        size: size_on(ctx.screen_rect().size()),
        // Too much is worked on here to lose sight of it by a click beside it.
        is_left_by_click: false,
    };
    let mut picked = None;
    let is_loaded = editor.loaded.is_some();
    let open = editor.loaded.as_ref().map(|loaded| return loaded.path.clone());
    let pick = |ui: &mut egui::Ui| {
        if is_loaded
        {
            picked = open_another(ui, beside.saves, open.as_deref());
        }
    };
    *open_window = sheet.show(ctx, pick, |ui| {
        if !is_loaded
        {
            nothing_open(ui, editor, beside.saves, action);
            return;
        }
        strip(ui, editor, action);
        let room = ui.available_rect_before_wrap();
        let (page, foot) = room.split_top_bottom_at_y(room.bottom() - FOOT_HEIGHT);
        let mut page = ui.new_child(egui::UiBuilder::new().max_rect(page.shrink2(vec2(SHEET_MARGIN, 12.0))).layout(Layout::top_down(Align::Min)));
        page.spacing_mut().item_spacing.y = 10.0;
        notices(&mut page, editor, action);
        match editor.tab
        {
            SaveEditorTab::Raw => save_editor_raw_tab(&mut page, editor),
            SaveEditorTab::Compare => save_editor_compare_tab(&mut page, editor, beside.titles, action),
            SaveEditorTab::Named =>
            {
                save_editor_preset(&mut page, editor, action);
                save_editor_named_values(&mut page, editor, action);
            }
            SaveEditorTab::Fields =>
            {
                save_editor_preset(&mut page, editor, action);
                save_editor_new_address(&mut page, editor, action);
                save_editor_controls(&mut page, editor);
                save_editor_rows(&mut page, editor);
            }
        }
        draw_foot(ui, foot, editor);
    });
    if let Some(path) = picked
    {
        *action = Some(SaveEditorAction::Open(path));
    }
}

fn pick_save() -> Option<PathBuf>
{
    return rfd::FileDialog::new().set_title("Select a save file").pick_file();
}

/// The button that opens another save: one of the game, or any file.
fn open_another(ui: &mut egui::Ui, saves: &[SaveToOpen], open: Option<&Path>) -> Option<PathBuf>
{
    let button = labeled_button(ui, Icon::Folder, "Open another…", Weight::Plain).explained(&hints::save_editor::OPEN_ANOTHER);
    if saves.is_empty()
    {
        return button.clicked().then(pick_save).flatten();
    }
    let menu = ui.id().with("open_another");
    if button.clicked()
    {
        ui.memory_mut(|memory| memory.toggle_popup(menu));
    }
    let mut picked = None;
    egui::popup_below_widget(ui, menu, &button, egui::PopupCloseBehavior::CloseOnClick, |ui| {
        ui.set_width(MENU_WIDTH);
        picked = saves_to_open_lines(ui, saves, open);
        ui.separator();
        if labeled_button(ui, Icon::Folder, "Choose a file…", Weight::Plain).explained(&hints::save_editor::CHOOSE_FILE).clicked()
        {
            picked = pick_save();
        }
    });
    return picked;
}

/// Where a save is asked for while none is open.
fn nothing_open(ui: &mut egui::Ui, editor: &mut SaveEditorState, saves: &[SaveToOpen], action: &mut Option<SaveEditorAction>)
{
    egui::Frame::new().inner_margin(Margin::same(SHEET_MARGIN as i8)).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 10.0;
        if let Some(error) = &editor.error
        {
            let color = colors(ui).danger;
            notice(ui, Icon::Warning, color, &as_sentence(error));
        }
        titled_card(ui, Icon::Saves, &hints::save_editor::OPEN_A_SAVE, |ui| {
            told(ui, "Every value of it can be looked at, and those that are understood can be changed. Nothing is written until you apply the changes to the save.");
            if let Some(path) = saves_to_open_lines(ui, saves, None)
            {
                *action = Some(SaveEditorAction::Open(path));
            }
            ui.horizontal(|ui| {
                let field = ui.add(text_field(&mut editor.path_input).hint_text("The path of a save").desired_width(PATH_WIDTH));
                let field = field.explained(&hints::save_editor::PATH);
                let is_entered = field.lost_focus() && ui.input(|input| return input.key_pressed(egui::Key::Enter));
                let typed = typed_path(&editor.path_input);
                let open = ui.add_enabled_ui(!typed.is_empty(), |ui| return labeled_button(ui, Icon::ChevronRight, "Open", Weight::Plain)).inner;
                let why_not = if typed.is_empty() { "No path is typed in yet" } else { "" };
                if (open.explained(hints::save_editor::OPEN.refused(why_not)).clicked() || is_entered) && !typed.is_empty()
                {
                    *action = Some(SaveEditorAction::Open(typed.into()));
                }
                if labeled_button(ui, Icon::Folder, "Choose a file…", Weight::Main).explained(&hints::save_editor::CHOOSE_FILE).clicked()
                    && let Some(path) = pick_save()
                {
                    *action = Some(SaveEditorAction::Open(path));
                }
            });
        });
    });
}

/// What to look at on the left, and what to do with the edits on the right.
/// The pages at the left, and what can be done at the right, or below them where both do not
/// fit into one line.
fn strip(ui: &mut egui::Ui, editor: &mut SaveEditorState, action: &mut Option<SaveEditorAction>)
{
    let fields = editor.loaded.as_ref().map(|loaded| return loaded.rows.len());
    let is_named = editor.loaded.as_ref().is_some_and(|loaded| return !loaded.sheet.groups.is_empty());
    sheet_strip(ui, |ui| {
        let is_one_line = ui.available_width() >= LEAST_FOR_ONE_LINE;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if is_named
            {
                choice(ui, &mut editor.tab, SaveEditorTab::Named, "Main", None).explained(&hints::save_editor::TAB_MAIN);
            }
            choice(ui, &mut editor.tab, SaveEditorTab::Fields, "All fields", fields).explained(&hints::save_editor::TAB_FIELDS);
            choice(ui, &mut editor.tab, SaveEditorTab::Compare, "Compare", None).explained(&hints::save_editor::TAB_COMPARE);
            choice(ui, &mut editor.tab, SaveEditorTab::Raw, "Bytes", None).explained(&hints::save_editor::TAB_BYTES);
            ui.add_space(8.0);
            if protection_chip(ui, !editor.edits.is_protected(), !editor.edits.is_empty())
            {
                *action = Some(SaveEditorAction::TurnProtection);
            }
            if is_one_line
            {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| save_editor_save_bar(ui, editor, action));
            }
        });
        if !is_one_line
        {
            ui.add_space(6.0);
            let line = vec2(ui.available_width(), ui.spacing().interact_size.y);
            ui.allocate_ui_with_layout(line, Layout::right_to_left(Align::Center), |ui| save_editor_save_bar(ui, editor, action));
        }
    });
}

/// What went wrong, and what the user has to decide or to know.
fn notices(ui: &mut egui::Ui, editor: &mut SaveEditorState, action: &mut Option<SaveEditorAction>)
{
    waiting_save(ui, editor, action);
    let [danger, warning] = [colors(ui).danger, colors(ui).warning];
    if let Some(error) = &editor.error
    {
        notice(ui, Icon::Warning, danger, &as_sentence(error));
    }
    if let Some(text) = editor.loaded.as_ref().and_then(|loaded| return loaded.warning.as_ref())
    {
        notice(ui, Icon::Warning, warning, text);
    }
    write_report(ui, editor);
    save_editor_warnings(ui, &editor.review);
    if editor.edits.is_empty()
    {
        way_back(ui, editor, action);
    }
}

/// What was written last, when there is something to know of it.
fn write_report(ui: &mut egui::Ui, editor: &mut SaveEditorState)
{
    let Some(report) = &editor.write_report else
    {
        return;
    };
    let mut is_read = false;
    let color = colors(ui).warning;
    notice_with(ui, Icon::Text, color, |ui| {
        ui.add(egui::Label::new(begun(&report.summary)).wrap()).explained(&hints::save_editor::REPORT);
        egui::ScrollArea::vertical().id_salt("write-notes").max_height(NOTES_HEIGHT).show(ui, |ui| {
            for note in &report.notes
            {
                ui.add(egui::Label::new(begun(note)).wrap());
            }
        });
        is_read = labeled_button(ui, Icon::Close, "Put this away", Weight::Plain).explained(&hints::save_editor::PUT_AWAY).clicked();
    });
    if is_read
    {
        editor.write_report = None;
    }
}

/// What the last edit of the save changed, and the way back from it.
fn way_back(ui: &mut egui::Ui, editor: &SaveEditorState, action: &mut Option<SaveEditorAction>)
{
    let Some(edit) = &editor.last_edit else
    {
        return;
    };
    let text = format!("Changed here on {}: {}", local_datetime(edit.edited_unix), edit.what());
    let color = colors(ui).accent;
    notice_with(ui, Icon::Edit, color, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(text).explained(&hints::save_editor::LAST_EDIT);
            let back = labeled_button(ui, Icon::Undo, "Put the save back", Weight::Plain);
            if back.explained(&hints::save_editor::PUT_BACK).clicked()
            {
                *action = Some(SaveEditorAction::TakeBack);
            }
        });
    });
}

/// Edits that are not written are never dropped without asking.
fn waiting_save(ui: &mut egui::Ui, editor: &mut SaveEditorState, action: &mut Option<SaveEditorAction>)
{
    let Some(waiting) = &editor.waiting else
    {
        return;
    };
    // With all of them taken back it still asks: they can be done again.
    let count = editor.review.count;
    let place = waiting.place.in_short();
    let (question, answer) = match count
    {
        0 => (format!("No edit is left to save. Open {place}?"), "Open"),
        _ => (format!("{} not saved yet. Drop them and open {place}? It also opens once they are saved.", changes(count)), "Drop them and open"),
    };
    let mut keeps_editing = false;
    let color = colors(ui).warning;
    notice_with(ui, Icon::Warning, color, |ui| {
        ui.add(egui::Label::new(question).wrap()).explained(&hints::save_editor::WAITING);
        ui.horizontal(|ui| {
            if labeled_button(ui, Icon::Folder, answer, Weight::Plain).explained(hints::save_editor::OPEN_WAITING.named(answer)).clicked()
            {
                *action = Some(SaveEditorAction::OpenWaiting);
            }
            keeps_editing = labeled_button(ui, Icon::Edit, "Keep editing", Weight::Main).explained(&hints::save_editor::KEEP_EDITING).clicked();
        });
    });
    if keeps_editing
    {
        editor.waiting = None;
    }
}

/// The last line: what was done last, and what the save is.
fn draw_foot(ui: &mut egui::Ui, area: egui::Rect, editor: &SaveEditorState)
{
    let colors = colors(ui);
    ui.painter().hline(area.x_range(), area.top(), Stroke::new(1.0_f32, colors.line));
    let inside = area.shrink2(vec2(SHEET_MARGIN, 0.0));
    let mut foot = ui.new_child(egui::UiBuilder::new().max_rect(inside).layout(Layout::right_to_left(Align::Center)));
    // The corner at the right end resizes the window.
    foot.add_space(8.0);
    let summary = editor.loaded.as_ref().map(|loaded| return loaded.summary.as_str()).unwrap_or_default();
    let width = inside.width() * 0.5;
    foot.allocate_ui_with_layout(vec2(width, FOOT_HEIGHT), Layout::right_to_left(Align::Center), |ui| {
        ui.add(egui::Label::new(theme::muted(ui, summary)).truncate()).explained(hints::save_editor::ABOUT_SAVE.now(summary));
    });
    foot.with_layout(Layout::left_to_right(Align::Center), |ui| {
        if let Some(message) = &editor.message
        {
            let (mark, _) = ui.allocate_exact_size(vec2(ICON_SIDE, ICON_SIDE), Sense::hover());
            Icon::Check.paint(ui.painter(), mark.center(), ICON_SIDE * 0.85, colors.done);
            let message = begun(message);
            let words = ui.add(egui::Label::new(egui::RichText::new(&message).size(theme::SMALL_SIZE)).truncate());
            words.explained(hints::save_editor::LAST_STEP.now(message.as_str()));
        }
    });
}

/// The words with a capital at the start.
fn begun(words: &str) -> String
{
    let mut letters = words.chars();
    return letters.next().map(|first| return first.to_uppercase().chain(letters).collect()).unwrap_or_default();
}
