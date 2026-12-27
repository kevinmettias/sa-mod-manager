//! The categories beside the map: how much of each is done, and which of them
//! are drawn.

use eframe::egui::{self, Color32, CornerRadius, Rect, pos2, vec2};
use std::collections::BTreeSet;
use super::markers::look_of;
use super::super::compact_text::as_sentence;
use super::super::icons::Icon;
use super::super::progress_marks::{paint_bar, share_of};
use super::super::super::theme::{self, colors};
use super::super::super::window::{MapPanelState, ShownMap};
use crate::capabilities::progress::CategoryProgress;
use crate::capabilities::world_map::regions::Tally;
use crate::capabilities::world_map::schema::LayerSpec;

const ROW_HEIGHT: f32 = 40.0;
const TILE_SIDE: f32 = 24.0;

/// The room of the eye at the right of a row.
const EYE_ROOM: f32 = 26.0;
/// The room of the word that shows one category alone.
const ONLY_ROOM: f32 = 40.0;

/// The categories to list. In a region these are the ones it has something of,
/// each with how much of that is done.
pub(super) fn listed_layers<'m>(panel: &MapPanelState, map: &'m ShownMap) -> Vec<(&'m LayerSpec, Option<Tally>)>
{
    let layers = map.model.layout.layers.iter();
    let Some(region) = &panel.region else
    {
        return layers.map(|layer| return (layer, None)).collect();
    };
    let tallies = map.model.regions();
    let there = layers.map(|layer| return (layer, tallies.cell(region, &layer.category)));
    return there.filter(|(_, tally)| return tally.total > 0).map(|(layer, tally)| return (layer, Some(tally))).collect();
}

pub(super) fn category_list(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap)
{
    let layers = listed_layers(panel, map);
    let hidden = layers.iter().filter(|(layer, _)| return panel.hidden_categories.contains(&layer.category)).count();
    ui.horizontal(|ui| {
        let shown = layers.len().saturating_sub(hidden);
        ui.label(theme::muted(ui, format!("{shown} of {} shown", layers.len())));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.add_enabled(shown > 0, egui::Button::new("None").small()).on_hover_text("Hide every category").clicked()
            {
                panel.hidden_categories.extend(layers.iter().map(|(layer, _)| return layer.category.clone()));
            }
            if ui.add_enabled(hidden > 0, egui::Button::new("All").small()).on_hover_text("Show every category").clicked()
            {
                panel.hidden_categories.clear();
            }
        });
    });
    egui::ScrollArea::vertical().id_salt("map_categories").auto_shrink([false, false]).min_scrolled_height(0.0).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        for (layer, tally) in &layers
        {
            let report = map.model.progress.categories.iter().find(|report| return report.id == layer.category);
            if let Some(report) = report
            {
                let tally = tally.unwrap_or(Tally { done: report.done, total: report.total });
                category_row(ui, panel, map, (report, tally));
            }
        }
    });
}

/// One category: a click shows or hides its markers.
fn category_row(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap, (report, tally): (&CategoryProgress, Tally))
{
    let category = &report.id;
    let is_shown = !panel.hidden_categories.contains(category);
    let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), egui::Sense::click());
    response.widget_info(|| {
        return egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, is_shown, &report.name);
    });
    if !ui.is_rect_visible(row)
    {
        return;
    }
    let is_near = ui.rect_contains_pointer(row) || response.has_focus();
    let colors = colors(ui);
    if is_near
    {
        ui.painter().rect_filled(row, CornerRadius::same(theme::CONTROL_CORNER), colors.hovered);
    }
    let inner = row.shrink2(vec2(8.0, 5.0));
    let mut painter = ui.painter().clone();
    if !is_shown
    {
        painter.set_opacity(0.42);
    }
    let tile = Rect::from_center_size(pos2(inner.left() + TILE_SIDE / 2.0, row.center().y), egui::Vec2::splat(TILE_SIDE));
    look_of(map, category).paint_tile(&painter, tile);

    let eye = pos2(inner.right() - 8.0, row.center().y);
    if is_near || !is_shown
    {
        let icon = if is_shown { Icon::Eye } else { Icon::EyeOff };
        icon.paint(ui.painter(), eye, 16.0, if is_near { colors.text } else { colors.faint });
    }
    let has_positions = map.model.markers.iter().any(|marker| return marker.category == *category && marker.world.is_some());
    let only = Rect::from_center_size(pos2(inner.right() - EYE_ROOM - ONLY_ROOM / 2.0, row.center().y), vec2(ONLY_ROOM, 24.0));
    let left = tile.right() + 10.0;
    let right = match (is_near, is_shown)
    {
        (true, _) => only.left() - 6.0,
        (false, true) => inner.right(),
        (false, false) => inner.right() - EYE_ROOM,
    };

    let ink = if tally.is_complete() { colors.done } else { colors.muted };
    let figure = painter.layout_no_wrap(format!("{}/{}", tally.done, tally.total), egui::FontId::proportional(theme::SMALL_SIZE), ink);
    let text_middle = row.top() + ROW_HEIGHT * 0.38;
    let figure_left = right - figure.size().x;
    painter.galley(pos2(figure_left, text_middle - figure.size().y / 2.0), figure, ink);
    let name = shortened_line(ui, &report.name, figure_left - 8.0 - left, colors.text);
    painter.galley(pos2(left, text_middle - name.size().y / 2.0), name, colors.text);
    let bar = Rect::from_min_max(pos2(left, row.bottom() - 11.0), pos2(right, row.bottom() - 7.0));
    paint_bar(&painter, bar, share_of(tally.done, tally.total), [colors.done, if is_near { colors.pressed } else { colors.line }]);

    if is_near && ui.put(only, egui::Button::new(theme::muted(ui, "Only")).small()).on_hover_text("Show this category alone").clicked()
    {
        panel.hidden_categories = all_but(map, category);
        return;
    }
    if response.on_hover_ui(|ui| row_hint(ui, report, is_shown, has_positions)).clicked() && !panel.hidden_categories.remove(category)
    {
        panel.hidden_categories.insert(category.to_string());
    }
}

/// One line of text that ends in a dot when it is wider than `width`.
pub(super) fn shortened_line(ui: &egui::Ui, text: &str, width: f32, color: Color32) -> std::sync::Arc<egui::Galley>
{
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), egui::TextStyle::Body.resolve(ui.style()), color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    return ui.fonts(|fonts| return fonts.layout_job(job));
}

fn all_but(map: &ShownMap, category: &str) -> BTreeSet<String>
{
    let others = map.model.layout.layers.iter().filter(|layer| return layer.category != category);
    return others.map(|layer| return layer.category.clone()).collect();
}

fn row_hint(ui: &mut egui::Ui, report: &CategoryProgress, is_shown: bool, has_positions: bool)
{
    ui.label(theme::strong(ui, report.name.as_str(), theme::BODY_SIZE));
    ui.label(theme::muted(ui, if is_shown { "Click to hide" } else { "Click to show" }));
    if !has_positions
    {
        ui.label(
            "The game's files give no positions for these, so they are listed but not on the map. \
             Your own map file can add them: see the notes below the list.",
        );
    }
    if let Some(reason) = &report.unknown_reason
    {
        ui.label(format!("Not known one by one: {reason}."));
    }
    if let Some(reason) = &report.not_counted
    {
        ui.label(as_sentence(reason));
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::sample_map;

    #[test]
    fn one_category_can_be_shown_alone()
    {
        let map = sample_map();
        assert_eq!(all_but(&map, "tags"), BTreeSet::from(["jumps".to_string()]));
    }
}
