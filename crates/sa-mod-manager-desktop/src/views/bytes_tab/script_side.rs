//! The side of the Bytes page that changes the file with a script.

use eframe::egui;
use super::super::super::window::{BytesPanelState, ScriptResult};
use super::super::hint::Explained;
use super::super::hints::bytes as hints;
use super::super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::page_parts::{counted, nothing_here, text_field, thousands, told};
use crate::prelude::AppError;
use crate::theme::{self, colors};
use crate::workspace::file_templates::own_template_folder;

const MOST_SAID: usize = 200;

pub(super) fn show(ui: &mut egui::Ui, panel: &mut BytesPanelState) -> Result<(), AppError>
{
    let mut done = panel.follow_script();
    if let Some(text) = panel.scripts.to_clipboard.take().and_then(|bytes| return String::from_utf8(bytes).ok())
    {
        ui.ctx().copy_text(text);
    }
    let mut asked = None;
    ui.horizontal_wrapped(|ui| {
        ui.add_enabled_ui(!panel.scripts.is_busy(), |ui| {
            for known in panel.scripts.known.iter().flatten()
            {
                if ui.button(&known.name).explained(hints::KNOWN_SCRIPT.named(&known.name).now(known.path.display().to_string())).clicked()
                {
                    asked = Some(known.path.clone());
                }
            }
            if labeled_button(ui, Icon::Folder, "Script…", Weight::Plain).explained(&hints::CHOOSE_SCRIPT).clicked()
            {
                let mut dialog = rfd::FileDialog::new().set_title("Change the file with a script").add_filter("Scripts", &["1sc", "bt"]);
                if let Some(folder) = own_template_folder().filter(|folder| return folder.is_dir())
                {
                    dialog = dialog.set_directory(folder);
                }
                asked = dialog.pick_file();
            }
        });
        if panel.scripts.is_busy()
        {
            ui.spinner();
        }
    });
    if let Some(script) = asked
    {
        done = done.and(panel.run_script(ui.ctx(), &script, Vec::new()));
    }
    let Some(mut result) = panel.scripts.result.take() else
    {
        if !panel.scripts.is_busy()
        {
            nothing_here(ui, "No script was run", "A script of 010 Editor changes what you marked, or the whole file. Nothing is written before you press Write");
        }
        return done;
    };
    let (runs_again, keeps_files) = answer(ui, &mut result);
    panel.scripts.result = Some(result);
    if runs_again
    {
        done = done.and(panel.run_script_again(ui.ctx()));
    }
    if keeps_files && let Some(folder) = rfd::FileDialog::new().set_title("Where the new files go").pick_folder()
    {
        done = done.and(panel.keep_made(&folder).map(drop));
    }
    return done;
}

/// Draw what the script did. Says whether it is to run again, and whether its files are to be written.
fn answer(ui: &mut egui::Ui, result: &mut ScriptResult) -> (bool, bool)
{
    let (mut runs_again, mut keeps_files) = (false, false);
    let what = match (&result.fault, result.has_changed)
    {
        (Some(_), _) => "it stopped, and the file is as it was",
        (None, true) => "the file is changed, and Ctrl+Z takes it back",
        (None, false) => "the file is as it was",
    };
    ui.horizontal(|ui| {
        ui.label(theme::muted(ui, format!("{}  \u{b7}  {what}", result.name)));
        if result.questions.is_empty() && icon_button(ui, Icon::Reload, &hints::SCRIPT_AGAIN).clicked()
        {
            runs_again = true;
        }
    });
    if let Some(fault) = &result.fault
    {
        ui.colored_label(colors(ui).warning, format!("It stopped at {fault}"));
    }
    for question in &mut result.questions
    {
        ui.label(theme::strong(ui, &question.text, theme::SMALL_SIZE));
        ui.add(text_field(&mut question.answer).desired_width(f32::INFINITY)).explained(&hints::SCRIPT_ANSWER);
    }
    if !result.questions.is_empty() && labeled_button(ui, Icon::Reload, "Run again with these answers", Weight::Plain).explained(&hints::SCRIPT_AGAIN).clicked()
    {
        runs_again = true;
    }
    let made = result.made_names();
    if !made.is_empty()
    {
        ui.label(theme::strong(ui, format!("It made {}", counted(made.len(), "file", "files")), theme::SMALL_SIZE));
        for (name, size) in &made
        {
            told(ui, &format!("{name}, {} bytes", thousands(*size)));
        }
        if labeled_button(ui, Icon::Export, "Write them to a folder…", Weight::Plain).explained(&hints::KEEP_MADE).clicked()
        {
            keeps_files = true;
        }
    }
    egui::ScrollArea::vertical().id_salt("bytes_script").auto_shrink([false, false]).show(ui, |ui| {
        for message in result.messages.iter().take(MOST_SAID)
        {
            ui.label(super::beside::mono(message.clone()));
        }
    });
    return (runs_again, keeps_files);
}
