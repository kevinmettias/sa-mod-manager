//! The fields that a template finds in the open file, as a tree. The value of the chosen one can be typed over.

use eframe::egui::{self, Label};
use super::super::super::window::{BytesPanelState, TemplateRow};
use super::super::hint::Explained;
use super::super::hints::bytes as hints;
use super::super::icons::{ICON_BUTTON_SIDE, Icon, Weight, icon_button, labeled_button};
use super::super::search_field::search_field;
use super::super::page_parts::{nothing_here, picker, thousands, told};
use super::super::typed_value::typed_over;
use super::beside::{LINE_HEIGHT, leading_line, mono};
use crate::prelude::{AppError, PathBuf};
use crate::theme::{self, colors};
use crate::workspace::file_templates::own_template_folder;

/// The room of one level of the tree.
const STEP: f32 = 14.0;
const FOLD_WIDTH: f32 = 20.0;
const MOST_SAID: usize = 4;
/// A longer list of names is typed and not chosen from.
const MOST_CHOICES: usize = 400;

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
            asked = asked_template("Read the file with a template");
        }
        if panel.templates.last.is_some() && !panel.templates.is_busy() && icon_button(ui, Icon::Reload, &hints::TEMPLATE_AGAIN).clicked()
        {
            done = panel.run_template_again(ui.ctx());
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
    done = done.and(changing(ui, panel));
    tree(ui, panel);
    return done;
}

/// Let the person name a template.
pub(super) fn asked_template(title: &str) -> Option<PathBuf>
{
    let mut dialog = rfd::FileDialog::new().set_title(title).add_filter("Templates", &["hexpat", "pat", "bt"]);
    if let Some(folder) = own_template_folder().filter(|folder| return folder.is_dir())
    {
        dialog = dialog.set_directory(folder);
    }
    return dialog.pick_file();
}

/// The value of the field that was clicked, to be typed over or chosen among the names it can have.
fn changing(ui: &mut egui::Ui, panel: &mut BytesPanelState) -> Result<(), AppError>
{
    let (Some(run), Some(open)) = (&panel.templates.run, &panel.open) else
    {
        return Ok(());
    };
    let row = run.chosen.and_then(|chosen| return run.rows.get(chosen));
    let Some((field, value)) = row.and_then(|row| return Some((&row.field, row.field.typed_value(&open.file.document)?))) else
    {
        if !run.rows.is_empty()
        {
            told(ui, "Click a field to change its value");
        }
        return Ok(());
    };
    let choices = field.choices();
    let mut typed = None;
    ui.horizontal(|ui| {
        ui.label(theme::strong(ui, &field.name, theme::SMALL_SIZE)).explained(hints::A_FIELD.named(&field.name));
        if !choices.is_empty() && choices.len() <= MOST_CHOICES
        {
            let list = picker("bytes_template_choice").selected_text(&value).show_ui(ui, |ui| {
                for choice in &choices
                {
                    if ui.selectable_label(*choice == value, *choice).clicked() && *choice != value
                    {
                        typed = Some((*choice).to_string());
                    }
                }
            });
            list.response.explained(&hints::FIELD_CHOICE);
        }
        if let Some(text) = typed_over(ui, &field.type_name, field.at, &value, hints::VALUE_HERE.named(&field.type_name))
        {
            typed = Some(text);
        }
    });
    return typed.map_or(Ok(()), |typed| return panel.write_field(ui.ctx(), &typed));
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
    let before = run.sought.clone();
    search_field(ui, &mut run.sought, ui.available_width() - 8.0, &hints::SEARCH_FIELDS);
    // Emptying the field with its button is no typing, so the letters themselves are compared.
    if run.sought != before
    {
        run.list();
    }
    let is_searched = !run.sought.trim().is_empty();
    let count = if is_searched { format!("{} of {} fields", thousands(run.found), thousands(run.rows.len())) } else { format!("{} fields", thousands(run.rows.len())) };
    ui.label(theme::muted(ui, format!("{}  \u{b7}  {count}", run.name)));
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
    let chosen = run.chosen;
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
                if row.has_children && !is_searched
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
                let text = line(ui, row);
                let text = if chosen == Some(*index) { text.color(colors(ui).accent).strong() } else { text };
                if leading_line(ui, text, hints::A_FIELD.named(&row.field.name).now(hint(row)))
                {
                    goes_to = Some((*index, row.field.at, row.field.length));
                }
            });
        }
    });
    if let Some(index) = turned
    {
        run.fold_or_unfold(index);
    }
    if let Some((index, at, length)) = goes_to
    {
        run.chosen = Some(index);
        panel.go_to(at, length);
    }
}

fn line(ui: &egui::Ui, row: &TemplateRow) -> egui::RichText
{
    let value = if row.value.is_empty() { String::new() } else { format!(" = {}", row.value) };
    let text = mono(format!("{}{value}", row.field.name));
    return if row.value.is_empty() { text.color(colors(ui).muted) } else { text };
}

fn hint(row: &TemplateRow) -> String
{
    let comment = row.field.comment.as_ref().filter(|comment| return !comment.is_empty()).map(|comment| return format!("\n{comment}")).unwrap_or_default();
    return format!("{}, {} bytes at {:X}{comment}", row.field.type_name, row.field.length, row.field.at);
}
