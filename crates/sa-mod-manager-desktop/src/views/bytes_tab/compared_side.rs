//! Beside the bytes: where the open file differs from another one, what stands there in both, and taking it over.

use eframe::egui;
use super::super::super::window::BytesPanelState;
use super::super::hint::Explained;
use super::super::hints::bytes as hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::thousands;
use super::beside::{LINE_HEIGHT, leading_line, mono};
use crate::prelude::AppError;
use crate::theme;

pub(super) fn show(ui: &mut egui::Ui, panel: &mut BytesPanelState) -> Result<(), AppError>
{
    let mut done = panel.follow_comparison();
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
    ui.label(theme::strong(ui, compared.path.file_name().unwrap_or_default().to_string_lossy(), theme::SMALL_SIZE)).explained(hints::OTHER_FILE.now(compared.path.display().to_string()));
    ui.label(theme::muted(ui, if count == 0 { "The files are the same".to_string() } else { format!("{}{more} places differ: here \u{2192} there", thousands(count)) }));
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
    });
    let mut goes_to = None;
    let differences = panel.open.as_ref().and_then(|open| return open.compared.as_ref()).map(|compared| return compared.differences.as_slice()).unwrap_or_default();
    egui::ScrollArea::vertical().id_salt("bytes_compared").auto_shrink([false, false]).show_rows(ui, LINE_HEIGHT, differences.len(), |ui, shown| {
        for difference in differences.get(shown).unwrap_or_default()
        {
            let length = difference.first.end.saturating_sub(difference.first.start);
            let field = panel.field_at(difference.first.start).map(|field| return format!("{}  ", field.path)).unwrap_or_default();
            let (own, other) = panel.both_sides(difference).unwrap_or_default();
            if leading_line(ui, mono(format!("{:08X}  {field}{own} \u{2192} {other}", difference.first.start)), &hints::A_DIFFERENCE)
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
