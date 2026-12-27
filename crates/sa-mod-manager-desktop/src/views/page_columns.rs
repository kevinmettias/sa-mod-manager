//! The columns of a page: beside each other where the window has the room, and
//! one under another where it has not.

use eframe::egui::{self, Align, Layout, vec2};
use super::cards::CARD_GAP;
use super::super::window::ManagerWindow;

/// The least a column takes: a line of a list, with its commands at the end.
const LEAST_COLUMN: f32 = 600.0;

/// Wider than this no line has to be, however wide the window is.
pub(super) const WIDEST_COLUMN: f32 = 1280.0;

/// The room of each column of a page of `width`, or nothing where the narrowest
/// would be too narrow.
fn widths(width: f32, shares: &[f32], least: f32) -> Option<Vec<f32>>
{
    // cast: allow a page has a handful of columns
    let gaps = CARD_GAP * shares.len().saturating_sub(1) as f32;
    let all: f32 = shares.iter().sum();
    let widths: Vec<f32> = shares.iter().map(|share| return (width - gaps) * share / all).collect();
    return widths.iter().all(|width| return *width >= least).then_some(widths);
}

/// One column: its part of the width, and what stands in it.
pub(super) struct PageColumn<'c>
{
    share: f32,
    draw: Box<dyn FnOnce(&mut ManagerWindow, &mut egui::Ui) + 'c>,
}

impl<'c> PageColumn<'c>
{
    pub(super) fn new(share: f32, draw: impl FnOnce(&mut ManagerWindow, &mut egui::Ui) + 'c) -> Self
    {
        return Self { share, draw: Box::new(draw) };
    }
}

/// Draw the columns, the most important one first: in a narrow window it stands
/// above the others.
pub(super) fn page_columns<const COUNT: usize>(ui: &mut egui::Ui, window: &mut ManagerWindow, columns: [PageColumn<'_>; COUNT])
{
    columns_from(LEAST_COLUMN, ui, window, columns);
}

/// The same with columns that may be as narrow as `least`.
pub(super) fn columns_from<const COUNT: usize>(least: f32, ui: &mut egui::Ui, window: &mut ManagerWindow, columns: [PageColumn<'_>; COUNT])
{
    let shares: Vec<f32> = columns.iter().map(|column| return column.share).collect();
    let Some(widths) = widths(ui.available_width(), &shares, least) else
    {
        for column in columns
        {
            (column.draw)(window, ui);
        }
        return;
    };
    ui.horizontal_top(|ui| {
        let within = ui.spacing().item_spacing.y;
        ui.spacing_mut().item_spacing.x = CARD_GAP;
        for (column, width) in columns.into_iter().zip(widths)
        {
            ui.allocate_ui_with_layout(vec2(width, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(width);
                // The cards space their own words; the gap is between the columns.
                ui.spacing_mut().item_spacing = vec2(ui.ctx().style().spacing.item_spacing.x, within);
                (column.draw)(window, ui);
            });
        }
    });
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn columns_stand_beside_each_other_only_where_each_has_its_room()
    {
        assert_eq!(widths(2010.0, &[1.0, 1.0], 600.0), Some(vec![1000.0, 1000.0]));
        assert_eq!(widths(2010.0, &[3.0, 1.0], 600.0), None, "the narrower one would be cut off");
        assert_eq!(widths(1100.0, &[1.0, 1.0], 600.0), None);
        assert_eq!(widths(2000.0, &[1.0, 1.0, 1.0], 600.0), Some(vec![660.0; 3]));
        assert_eq!(widths(700.0, &[1.0], 600.0), Some(vec![700.0]));
    }
}
