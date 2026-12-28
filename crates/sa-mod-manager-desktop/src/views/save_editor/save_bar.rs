//! The Save Editor's line for writing: which save is open, saving the staged
//! edits, taking them back and doing them again, and what to know before.

use eframe::egui;
use super::super::super::window::{EditReview, SaveEditorLoaded, SaveEditorState, SavePlace, StagedEdits};
use super::super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::page_parts::notice;
use super::value_check::{field_names, unproven_notice};
use super::window_frame::window_id;
use super::SaveEditorAction;
use crate::theme::colors;

const UNDO: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Z);
const REDO: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Y);
const REDO_TOO: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT), egui::Key::Z);

/// Undo and redo from the keyboard, while the editor is the window in front and
/// asks nothing. A text field that is being typed into has its own undo, and
/// keeps these keys.
pub(super) fn undo_keys(ctx: &egui::Context, editor: &mut SaveEditorState)
{
    let is_in_front = ctx.top_layer_id() == Some(egui::LayerId::new(egui::Order::Middle, window_id()));
    if editor.loaded.is_none() || editor.waiting.is_some() || !is_in_front || is_typing(ctx)
    {
        return;
    }
    // A shortcut without Shift is also met with Shift held, so the longer one is asked first.
    let (is_redo, is_undo) = ctx.input_mut(|input| {
        let is_redo = input.consume_shortcut(&REDO_TOO) || input.consume_shortcut(&REDO);
        return (is_redo, input.consume_shortcut(&UNDO));
    });
    if is_redo
    {
        step(editor, "Done again", StagedEdits::redo);
    }
    if is_undo
    {
        step(editor, "Undone", StagedEdits::undo);
    }
}

fn is_typing(ctx: &egui::Context) -> bool
{
    let focused = ctx.memory(|memory| return memory.focused());
    return focused.is_some_and(|id| return egui::TextEdit::load_state(ctx, id).is_some());
}

fn step(editor: &mut SaveEditorState, word: &str, take: fn(&mut StagedEdits) -> Option<String>)
{
    if let Some(label) = take(&mut editor.edits)
    {
        editor.error = None;
        editor.message = Some(format!("{word}: {label}"));
    }
}

/// The buttons themselves, the first one at the right end.
pub(super) fn save_editor_save_bar(ui: &mut egui::Ui, editor: &mut SaveEditorState, action: &mut Option<SaveEditorAction>)
{
    let Some(loaded) = &editor.loaded else
    {
        return;
    };
    let count = editor.review.count;
    let can_save = count > 0 && editor.review.problems.is_empty();
    let save = ui.add_enabled_ui(can_save, |ui| return labeled_button(ui, Icon::Saves, &save_label(count), Weight::Main)).inner;
    if save.on_hover_text(save_meaning(&loaded.place)).on_disabled_hover_text(why_not(count)).clicked()
    {
        *action = Some(SaveEditorAction::Apply);
    }
    let copy = ui.add_enabled_ui(can_save, |ui| return labeled_button(ui, Icon::Copy, "Save a copy…", Weight::Plain)).inner;
    let copy = copy.on_hover_text("Look at the changes, then write the changed save to another file. The opened one stays as it is");
    let copy = copy.on_disabled_hover_text(why_not(count));
    if copy.clicked()
        && let Some(path) = ask_for_output(loaded)
    {
        *action = Some(SaveEditorAction::SaveAs(path));
    }
    ui.add_space(6.0);
    let discard = (count > 0).then(|| return "Discard all edits. Undo brings them back".to_string());
    if history_button(ui, Icon::Remove, discard, "Nothing is changed")
    {
        *action = Some(SaveEditorAction::Discard);
    }
    let redo = editor.edits.redo_label().map(|label| return format!("Do {label} again (Ctrl+Y)"));
    if history_button(ui, Icon::Redo, redo, "Nothing was undone")
    {
        *action = Some(SaveEditorAction::Redo);
    }
    let undo = editor.edits.undo_label().map(|label| return format!("Undo {label} (Ctrl+Z)"));
    if history_button(ui, Icon::Undo, undo, "Nothing to undo")
    {
        *action = Some(SaveEditorAction::Undo);
    }
}

/// Do what the undo, redo and discard buttons ask for.
pub(super) fn save_editor_history(editor: &mut SaveEditorState, action: &SaveEditorAction)
{
    match action
    {
        SaveEditorAction::Undo => step(editor, "Undone", StagedEdits::undo),
        SaveEditorAction::Redo => step(editor, "Done again", StagedEdits::redo),
        _ =>
        {
            let count = editor.edits.discard_all();
            editor.error = None;
            editor.message = Some(format!("Discarded {}", changes(count)));
        }
    }
}

/// A button that can be used while there is a `meaning`, which says what it does.
fn history_button(ui: &mut egui::Ui, icon: Icon, meaning: Option<String>, nothing: &str) -> bool
{
    let name = meaning.as_deref().unwrap_or(nothing);
    return ui.add_enabled_ui(meaning.is_some(), |ui| return icon_button(ui, icon, name).clicked()).inner;
}

/// What the user has to know before the edits are written.
pub(super) fn save_editor_warnings(ui: &mut egui::Ui, review: &EditReview)
{
    if !review.problems.is_empty()
    {
        let reasons: Vec<&str> = review.problems.values().map(String::as_str).collect();
        let text = format!("Values that do not fit, so nothing can be saved yet: {}", field_names(&review.refused));
        let color = colors(ui).danger;
        notice(ui, Icon::Warning, color, &text).on_hover_text(reasons.join("\n"));
    }
    if let Some(text) = unproven_notice(&review.unproven)
    {
        let color = colors(ui).warning;
        notice(ui, Icon::Warning, color, &text).on_hover_text(review.unproven.join("\n"));
    }
}

fn save_label(count: usize) -> String
{
    return if count == 0 { "Apply to save…".to_string() } else { format!("Apply {} to save…", changes(count)) };
}

pub(in crate::views) fn changes(count: usize) -> String
{
    return if count == 1 { "1 change".to_string() } else { format!("{count} changes") };
}

fn save_meaning(place: &SavePlace) -> String
{
    return match place
    {
        SavePlace::File(path) => format!("Look at what would change in {}, and what could break, before anything is written", path.display()),
        SavePlace::InSet(_) => {
            "Look at what would change, and what could break, before anything is written. It becomes a new revision of the save set".to_string()
        }
    };
}

fn why_not(count: usize) -> &'static str
{
    return if count == 0 { "Nothing is changed" } else { "Some values do not fit their fields" };
}

/// Ask where a changed copy goes, with the save's own name filled in: the games
/// find a save by its name.
fn ask_for_output(loaded: &SaveEditorLoaded) -> Option<std::path::PathBuf>
{
    let name = loaded.path.file_name().map(|name| return name.to_string_lossy().into_owned()).unwrap_or_default();
    return rfd::FileDialog::new().set_title("Save a changed copy as").set_file_name(name).save_file();
}

#[cfg(test)]
mod tests
{
    use super::super::tests::{editor_on_sample, fixture_root};
    use super::*;
    use crate::window::WaitingSave;

    /// Draw the editor's window and another one, with these keys pressed.
    fn frame(context: &egui::Context, editor: &mut SaveEditorState, key: Option<egui::Key>)
    {
        let modifiers = egui::Modifiers { ctrl: true, command: true, ..egui::Modifiers::NONE };
        let events = key.map(|key| {
            return egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
        });
        let input = egui::RawInput { modifiers, events: events.into_iter().collect(), ..egui::RawInput::default() };
        let _ = context.run(input, |context| {
            undo_keys(context, editor);
            egui::Window::new("Save Editor").id(window_id()).show(context, |ui| return ui.label("fields"));
            egui::Window::new("Other").show(context, |ui| return ui.label("something else"));
        });
    }

    #[test]
    fn the_keys_undo_only_in_the_window_in_front_that_asks_nothing()
    {
        let root = fixture_root("editor-undo-keys");
        let (mut ui, path) = editor_on_sample(&root);
        let editor = &mut ui.save_editor;
        editor.edits.change("player_info.money", Some("7".to_string()));
        let context = egui::Context::default();
        let layer = |id: egui::Id| return egui::LayerId::new(egui::Order::Middle, id);

        frame(&context, editor, None);
        // What is on top is settled at the end of a frame.
        context.move_to_top(layer(egui::Id::new("Other")));
        frame(&context, editor, None);
        frame(&context, editor, Some(egui::Key::Z));
        assert_eq!(editor.edits.len(), 1, "the other window is in front");

        context.move_to_top(layer(window_id()));
        frame(&context, editor, None);
        editor.waiting = Some(WaitingSave { place: SavePlace::File(path.clone()), shown: path });
        frame(&context, editor, Some(egui::Key::Z));
        assert_eq!(editor.edits.len(), 1, "a question is open");

        editor.waiting = None;
        frame(&context, editor, Some(egui::Key::Z));
        assert!(editor.edits.is_empty());
        frame(&context, editor, Some(egui::Key::Y));
        assert_eq!(editor.edits.len(), 1);
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }
}
