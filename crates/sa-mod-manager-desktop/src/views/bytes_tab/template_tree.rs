//! The fields that a template finds in the open file, as a tree.

use eframe::egui::{self, Label};
use super::super::super::window::{BytesPanelState, TemplateRow};
use super::super::hint::Explained;
use super::super::hints::bytes as hints;
use super::super::icons::{ICON_BUTTON_SIDE, Icon, Weight, icon_button, labeled_button};
use super::super::page_parts::{nothing_here, thousands, told};
use super::beside::{LINE_HEIGHT, leading_line, mono};
use crate::prelude::AppError;
use crate::theme::{self, colors};
use crate::workspace::file_templates::own_template_folder;

/// The room of one level of the tree.
const STEP: f32 = 14.0;
const FOLD_WIDTH: f32 = 20.0;
const MOST_SAID: usize = 4;

pub(super) fn show(ui: &mut egui::Ui, panel: &mut BytesPanelState) -> Result<(), AppError>
{
    let mut done = panel.follow_templates(ui.ctx());
    let mut asked = None;
    ui.horizontal_wrapped(|ui| {
        for known in panel.templates.fitting.iter().flatten()
        {
            if ui.button(&known.name).explained(hints::KNOWN_TEMPLATE.named(&known.name).now(known.path.display().to_string())).clicked()
            {
                asked = Some(known.path.clone());
            }
        }
        if labeled_button(ui, Icon::Folder, "Template…", Weight::Plain).explained(&hints::CHOOSE_TEMPLATE).clicked()
        {
            let mut dialog = rfd::FileDialog::new().set_title("Read the file with a template").add_filter("Templates", &["hexpat", "pat", "bt"]);
            if let Some(folder) = own_template_folder().filter(|folder| return folder.is_dir())
            {
                dialog = dialog.set_directory(folder);
            }
            asked = dialog.pick_file();
        }
        if let Some(last) = panel.templates.last.clone().filter(|_| return !panel.templates.is_busy())
            && icon_button(ui, Icon::Reload, &hints::TEMPLATE_AGAIN).clicked()
        {
            asked = Some(last);
        }
        if panel.templates.is_busy()
        {
            ui.spinner();
        }
    });
    if let Some(path) = asked
    {
        done = done.and(panel.run_template(ui.ctx(), &path));
    }
    tree(ui, panel);
    return done;
}

fn tree(ui: &mut egui::Ui, panel: &mut BytesPanelState)
{
    let Some(run) = &mut panel.templates.run else
    {
        if !panel.templates.is_busy()
        {
            let has_fitting = panel.templates.fitting.as_ref().is_some_and(|fitting| return !fitting.is_empty());
            nothing_here(ui, "No template was run", if has_fitting { "The ones above say that they are for files like this" } else { "No template on this computer says that it is for a file like this" });
        }
        return;
    };
    ui.label(theme::muted(ui, format!("{}  \u{b7}  {} fields", run.name, thousands(run.rows.len()))));
    if let Some(fault) = &run.fault
    {
        ui.colored_label(colors(ui).warning, format!("It stopped at {fault}"));
    }
    for message in run.messages.iter().take(MOST_SAID)
    {
        told(ui, message);
    }
    let mut goes_to = None;
    let mut turned = None;
    let area = egui::ScrollArea::vertical().id_salt("bytes_template").auto_shrink([false, false]);
    area.show_rows(ui, ICON_BUTTON_SIDE, run.listed.len(), |ui, shown| {
        for index in run.listed.get(shown).unwrap_or_default()
        {
            let Some(row) = run.rows.get(*index) else
            {
                continue;
            };
            ui.horizontal(|ui| {
                ui.set_min_height(ICON_BUTTON_SIDE);
                // cast: allow a tree is some dozen levels deep
                ui.add_space(STEP * row.depth as f32);
                if row.has_children
                {
                    let (icon, name) = if run.is_unfolded(*index) { (Icon::ChevronDown, "Fold") } else { (Icon::ChevronRight, "Unfold") };
                    if icon_button(ui, icon, hints::FOLD.named(name)).clicked()
                    {
                        turned = Some(*index);
                    }
                }
                else
                {
                    ui.add_sized([FOLD_WIDTH, LINE_HEIGHT], Label::new(""));
                }
                if leading_line(ui, line(ui, row), hints::A_FIELD.named(&row.name).now(hint(row)))
                {
                    goes_to = Some((row.at, row.length));
                }
            });
        }
    });
    if let Some(index) = turned
    {
        run.fold_or_unfold(index);
    }
    if let Some((at, length)) = goes_to
    {
        panel.go_to(at, length);
    }
}

fn line(ui: &egui::Ui, row: &TemplateRow) -> egui::RichText
{
    let value = if row.value.is_empty() { String::new() } else { format!(" = {}", row.value) };
    let text = mono(format!("{}{value}", row.name));
    return if row.value.is_empty() { text.color(colors(ui).muted) } else { text };
}

fn hint(row: &TemplateRow) -> String
{
    let comment = if row.comment.is_empty() { String::new() } else { format!("\n{}", row.comment) };
    return format!("{}, {} bytes at {:X}{comment}", row.type_name, row.length, row.at);
}
