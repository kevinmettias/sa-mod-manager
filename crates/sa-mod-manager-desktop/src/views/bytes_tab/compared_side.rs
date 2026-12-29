//! Beside the bytes: where the open file differs from another one, what stands there in both, and taking it over.

use eframe::egui;
use super::super::super::window::BytesPanelState;
use super::super::hint::Explained;
use super::super::hints::bytes as hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{code_line_height, notice, thousands};
use super::super::search_field::search_field;
use super::beside::{leading_line, mono};
use super::template_tree::asked_template;
use crate::byte_templates::{NamedDifference, NamedValue};
use crate::prelude::AppError;
use crate::theme::{self, colors};

pub(super) fn show(ui: &mut egui::Ui, panel: &mut BytesPanelState) -> Result<(), AppError>
{
    let mut done = panel.follow_comparison().and(saves_row(ui, panel));
    let Some(compared) = panel.open.as_ref().and_then(|open| return open.compared.as_ref()) else
    {
        return done;
    };
    let count = compared.differences.len();
    let more = if compared.is_cut { " and more" } else { "" };
    let marked = panel.marked();
    let is_at_one = compared.differences.iter().any(|difference| {
        let is_here = difference.first.is_empty() && difference.first.start == marked.start;
        return is_here || difference.first.start < marked.end && marked.start < difference.first.end;
    });
    let is_before = panel.is_beside_the_save_before();
    let other_name = compared.path.file_name().unwrap_or_default().to_string_lossy();
    let title = if is_before { format!("Since the save before, {other_name}") } else { other_name.into_owned() };
    ui.label(theme::strong(ui, title, theme::SMALL_SIZE)).explained(hints::OTHER_FILE.now(compared.path.display().to_string()));
    let sides = if is_before { "before \u{2192} now" } else { "here \u{2192} there" };
    ui.label(theme::muted(ui, if count == 0 { "Nothing differs".to_string() } else { format!("{}{more} places differ: {sides}", thousands(count)) }));
    ui.horizontal_wrapped(|ui| {
        ui.add_enabled_ui(is_at_one, |ui| {
            let why_not = if is_at_one { "" } else { "Nothing differs in the marked part." };
            if labeled_button(ui, Icon::Import, "Take this over", Weight::Plain).explained(hints::TAKE_THIS.refused(why_not)).clicked()
            {
                done = panel.take_over(true).map(drop);
            }
        });
        ui.add_enabled_ui(count > 0, |ui| {
            let why_not = if count > 0 { "" } else { "The files are the same." };
            if labeled_button(ui, Icon::Import, "Take all over", Weight::Plain).explained(hints::TAKE_ALL.refused(why_not)).clicked()
            {
                done = panel.take_over(false).map(drop);
            }
        });
        if ui.checkbox(&mut panel.finds_moves, "Find moved bytes").explained(&hints::FIND_MOVES).changed()
        {
            done = panel.compare_again();
        }
        let mut is_by_names = panel.named.is_on;
        if ui.checkbox(&mut is_by_names, "By the names of a template").explained(&hints::BY_NAMES).changed()
        {
            // The one that was used last, one that fits, or one that the person names.
            let known = panel.templates.last.clone().or_else(|| return panel.templates.fitting.as_ref()?.first().map(|known| return known.path.clone()));
            match known.or_else(|| return asked_template("Compare by the names of a template")).filter(|_| return is_by_names)
            {
                Some(template) => panel.compare_by_names(&template),
                None => panel.named.is_on = false,
            }
        }
    });
    if panel.named.is_on
    {
        let followed = panel.follow_names(ui.ctx());
        named_list(ui, panel, is_before);
        return done.and(followed);
    }
    let mut goes_to = None;
    let differences = panel.open.as_ref().and_then(|open| return open.compared.as_ref()).map(|compared| return compared.differences.as_slice()).unwrap_or_default();
    let height = code_line_height(ui);
    egui::ScrollArea::vertical().id_salt("bytes_compared").auto_shrink([false, false]).show_rows(ui, height, differences.len(), |ui, shown| {
        for difference in differences.get(shown).unwrap_or_default()
        {
            let length = difference.first.end.saturating_sub(difference.first.start);
            let field = panel.field_at(difference.first.start).map(|field| return format!("{}  ", field.path)).unwrap_or_default();
            let (own, other) = panel.both_sides(difference).unwrap_or_default();
            // What the game changed reads in the order in which it happened.
            let (from, to) = if is_before { (other, own) } else { (own, other) };
            if leading_line(ui, mono(format!("{:08X}  {field}{from} \u{2192} {to}", difference.first.start)), &hints::A_DIFFERENCE)
            {
                goes_to = Some((difference.first.start, length));
            }
        }
    });
    if let Some((at, length)) = goes_to
    {
        panel.go_to(at, length);
    }
    return done;
}

/// The values that are different, by their names.
fn named_list(ui: &mut egui::Ui, panel: &mut BytesPanelState, is_before: bool)
{
    let template = panel.templates.last.as_ref().and_then(|path| return path.file_name()).unwrap_or_default().to_string_lossy().into_owned();
    let Some(found) = panel.named.found.as_ref().filter(|_| return !panel.named.is_busy()) else
    {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(theme::muted(ui, format!("Reading both files with {template}")));
        });
        return;
    };
    let count = if found.count == 0 { "No value differs".to_string() } else { format!("{} values differ", thousands(found.count)) };
    ui.label(theme::muted(ui, format!("{template}  \u{b7}  {count}")));
    if found.count > 0
    {
        search_field(ui, &mut panel.named.search, ui.available_width() - 8.0, &hints::SEARCH_DIFFERENCES);
    }
    let sought = panel.named.search.to_lowercase();
    let listed: Vec<&NamedDifference> = found.listed.iter().filter(|one| return sought.is_empty() || one.name.to_lowercase().contains(&sought)).collect();
    let mut goes_to = None;
    let height = code_line_height(ui);
    egui::ScrollArea::vertical().id_salt("bytes_compared_names").auto_shrink([false, false]).show_rows(ui, height, listed.len(), |ui, shown| {
        for one in listed.get(shown).unwrap_or_default()
        {
            let told = |value: &NamedValue| return if value.shown.is_empty() { format!("{} bytes", value.length) } else { value.shown.clone() };
            let (from, to) = if is_before { (&one.second, &one.first) } else { (&one.first, &one.second) };
            let words = match (from, to)
            {
                (Some(from), Some(to)) => format!("{} \u{2192} {}", told(from), told(to)),
                (Some(from), None) => format!("{} {}", told(from), if is_before { "are gone" } else { "only here" }),
                (None, to) => format!("{} {}", to.as_ref().map(told).unwrap_or_default(), if is_before { "are new" } else { "only there" }),
            };
            let moved = one.name_there.as_ref().map(|there| return format!("In the other file it is {there}, as the list has another length there.")).unwrap_or_default();
            if leading_line(ui, mono(format!("{}  {words}", one.name)), hints::A_NAMED_DIFFERENCE.named(&one.name).about(&moved))
            {
                goes_to = one.first.as_ref().map(|value| return (value.at, value.length));
            }
        }
    });
    if let Some((at, length)) = goes_to
    {
        panel.go_to(at, length);
    }
}

/// What is said and can be done while the saves of a game are followed.
fn saves_row(ui: &mut egui::Ui, panel: &mut BytesPanelState) -> Result<(), AppError>
{
    let Some(saves) = &panel.saves else
    {
        return Ok(());
    };
    let (count, left_out, folder) = (saves.count, saves.ignored.len(), saves.folder().display().to_string());
    let words = if count == 0
    {
        "Waiting for the next save. Save in the game without doing anything first: what differs then changes in every save".to_string()
    }
    else if left_out == 0
    {
        "Did you do nothing before this save? Then leave these places out, and the next saves show only what you did".to_string()
    }
    else
    {
        format!("Do one thing in the game and save. {} places that change anyway are left out", thousands(left_out))
    };
    notice(ui, Icon::Eye, colors(ui).accent, &words).explained(hints::FOLLOWED_FOLDER.now(folder));
    let mut done = Ok(());
    ui.horizontal_wrapped(|ui| {
        ui.add_enabled_ui(count > 0, |ui| {
            let why_not = if count > 0 { "" } else { "The game has not saved yet." };
            if labeled_button(ui, Icon::Check, "These change anyway", Weight::Main).explained(hints::CHANGE_ANYWAY.refused(why_not)).clicked()
            {
                done = panel.ignore_differences();
            }
        });
        if left_out > 0 && ui.button("Show them again").explained(&hints::SHOW_AGAIN).clicked()
        {
            done = panel.ignore_nothing();
        }
        if labeled_button(ui, Icon::Close, "Stop following", Weight::Plain).explained(&hints::STOP_FOLLOWING).clicked()
        {
            done = panel.follow_saves(false);
        }
    });
    ui.add_space(4.0);
    return done;
}
