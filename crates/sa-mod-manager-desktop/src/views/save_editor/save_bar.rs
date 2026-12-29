//! The Save Editor's line for writing: which save is open, saving the staged
//! edits, taking them back and doing them again, and what to know before.

use eframe::egui;
use super::super::super::window::{EditReview, SaveEditorLoaded, SaveEditorState, SavePlace, StagedEdits};
use super::super::hint::{Explained, Hint, Said};
use super::super::hints;
use super::super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::page_parts::notice_with;
use super::value_check::{field_names, unproven_notice};
use super::window_frame::window_id;
use super::SaveEditorAction;
use crate::theme::colors;

const UNDO: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Z);
const REDO: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Y);
const REDO_TOO: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT), egui::Key::Z);

const SAVE: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::S);

/// Whether the editor is the window in front and asks nothing.
fn takes_keys(ctx: &egui::Context, editor: &SaveEditorState) -> bool
{
    let is_in_front = ctx.top_layer_id() == Some(egui::LayerId::new(egui::Order::Middle, window_id()));
    return editor.loaded.is_some() && editor.waiting.is_none() && is_in_front;
}

/// Whether there is something to write, and nothing that cannot be.
fn can_save(editor: &SaveEditorState) -> bool
{
    return editor.review.count > 0 && editor.review.problems.is_empty();
}

/// Whether Ctrl+S asks for the last look at the changes, as the button does.
pub(super) fn is_save_asked(ctx: &egui::Context, editor: &SaveEditorState) -> bool
{
    return takes_keys(ctx, editor) && can_save(editor) && ctx.input_mut(|input| return input.consume_shortcut(&SAVE));
}

/// Undo and redo from the keyboard, while the editor is the window in front and
/// asks nothing. A text field that is being typed into has its own undo, and
/// keeps these keys.
pub(super) fn undo_keys(ctx: &egui::Context, editor: &mut SaveEditorState)
{
    if !takes_keys(ctx, editor) || is_typing(ctx)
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
    let can_save = can_save(editor);
    let refused = if can_save { "" } else { why_not(count) };
    let label = save_label(count);
    let save = ui.add_enabled_ui(can_save, |ui| return labeled_button(ui, Icon::Saves, &label, Weight::Main)).inner;
    let said = hints::save_editor::APPLY.named(label.as_str()).now(save_target(&loaded.place)).refused(refused);
    if save.explained(said).clicked()
    {
        *action = Some(SaveEditorAction::Apply);
    }
    let copy = ui.add_enabled_ui(can_save, |ui| return labeled_button(ui, Icon::Copy, "Save a copy…", Weight::Plain)).inner;
    if copy.explained(hints::save_editor::SAVE_COPY.refused(refused)).clicked()
        && let Some(path) = ask_for_output(loaded)
    {
        *action = Some(SaveEditorAction::SaveAs(path));
    }
    // A save of a set is one of several that belong together, and is changed only as a save.
    if let SavePlace::File(path) = &loaded.place
        && icon_button(ui, Icon::Bytes, &hints::save_editor::OPEN_BYTES).clicked()
    {
        *action = Some(SaveEditorAction::ShowBytes(path.clone()));
    }
    ui.add_space(6.0);
    let discard = (count > 0).then(|| return changes(count));
    if history_button(ui, Icon::Remove, &hints::save_editor::DISCARD, (discard.as_deref(), "Nothing is changed"))
    {
        *action = Some(SaveEditorAction::Discard);
    }
    if history_button(ui, Icon::Redo, &hints::save_editor::REDO, (editor.edits.redo_label(), "Nothing was undone"))
    {
        *action = Some(SaveEditorAction::Redo);
    }
    if history_button(ui, Icon::Undo, &hints::save_editor::UNDO, (editor.edits.undo_label(), "Nothing to undo"))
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

/// A button that can be used while there is a `step` for it, which its hint names.
fn history_button(ui: &mut egui::Ui, icon: Icon, hint: &Hint, (step, nothing): (Option<&str>, &str)) -> bool
{
    let said = step.map_or_else(|| return hint.refused(nothing), |step| return hint.now(format!("It is about {step}")));
    return ui.add_enabled_ui(step.is_some(), |ui| return icon_button(ui, icon, said).clicked()).inner;
}

/// What the user has to know before the edits are written.
pub(super) fn save_editor_warnings(ui: &mut egui::Ui, review: &EditReview)
{
    if !review.problems.is_empty()
    {
        let reasons: Vec<&str> = review.problems.values().map(String::as_str).collect();
        let text = format!("Values that do not fit, so nothing can be saved yet: {}", field_names(&review.refused));
        let color = colors(ui).danger;
        warning(ui, color, text, hints::save_editor::UNFIT.now(reasons.join("\n")));
    }
    if let Some(text) = unproven_notice(&review.unproven)
    {
        let color = colors(ui).warning;
        warning(ui, color, text, hints::save_editor::UNPROVEN.now(review.unproven.join("\n")));
    }
}

/// A notice whose words themselves say more under the pointer: they lie above the
/// ground that the notice would answer with.
fn warning(ui: &mut egui::Ui, color: egui::Color32, text: String, said: Said<'_>)
{
    notice_with(ui, Icon::Warning, color, |ui| {
        ui.add(egui::Label::new(text).wrap()).explained(said);
    });
}

fn save_label(count: usize) -> String
{
    return if count == 0 { "Apply to save…".to_string() } else { format!("Apply {} to save…", changes(count)) };
}

pub(in crate::views) fn changes(count: usize) -> String
{
    return if count == 1 { "1 change".to_string() } else { format!("{count} changes") };
}

/// Where the changes are going to be written.
fn save_target(place: &SavePlace) -> String
{
    return match place
    {
        SavePlace::File(path) => format!("The changes are meant for {}", path.display()),
        SavePlace::InSet(_) => "The changes become a new revision of the save set, which the next launch plays".to_string(),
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
    use super::super::value_check::review_edits;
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
    fn ctrl_s_asks_for_the_last_look_only_when_all_of_it_can_be_written()
    {
        let root = fixture_root("editor-save-key");
        let (mut ui, _) = editor_on_sample(&root);
        let editor = &mut ui.save_editor;
        let context = egui::Context::default();
        let mut is_asked = |editor: &mut SaveEditorState, money: Option<&str>| {
            if let Some(money) = money
            {
                editor.edits.change("player_info.money", Some(money.to_string()));
            }
            if let Some(loaded) = &editor.loaded
            {
                review_edits(&mut editor.review, loaded, &editor.edits);
            }
            let modifiers = egui::Modifiers { ctrl: true, command: true, ..egui::Modifiers::NONE };
            let mut asked = Vec::new();
            for events in [Vec::new(), vec![egui::Event::Key { key: egui::Key::S, physical_key: None, pressed: true, repeat: false, modifiers }]]
            {
                let input = egui::RawInput { modifiers, events, ..egui::RawInput::default() };
                let _ = context.run(input, |context| {
                    asked.push(is_save_asked(context, editor));
                    egui::Window::new("Save Editor").id(window_id()).show(context, |ui| return ui.label("fields"));
                });
            }
            return asked;
        };
        assert_eq!(is_asked(editor, None), [false, false], "nothing is changed");
        assert_eq!(is_asked(editor, Some("7")), [false, true]);
        assert_eq!(is_asked(editor, Some("much")), [false, false], "that is no amount");
        std::fs::remove_dir_all(&root).expect("remove fixture");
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
