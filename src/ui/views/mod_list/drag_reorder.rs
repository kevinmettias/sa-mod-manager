//! Drag-to-reorder: the drop target under a dragged row and the move it lands.

use eframe::egui;

pub(in crate::ui::views) const DROP_TARGET_STROKE_WIDTH: f32 = 2.0;

pub(in crate::ui::views) fn mod_row_drop_release(
    ui: &egui::Ui,
    row: &egui::Response,
    row_zone: &egui::Response,
    idx: usize,
) -> Option<(usize, usize)>
{
    let payload = row_zone.dnd_release_payload::<usize>()?;
    let center_y = row.rect.center().y;
    let pointer_y = ui
        .input(|input| input.pointer.interact_pos().map(|pos| pos.y))
        .unwrap_or(center_y);
    let drop_index = if pointer_y < center_y { idx } else { idx.saturating_add(1) };
    return Some((*payload, drop_index));
}

pub(in crate::ui::views) fn draw_mod_row_drop_hover(ui: &egui::Ui, row: &egui::Response, row_zone: &egui::Response)
{
    if row_zone.dnd_hover_payload::<usize>().is_none()
    {
        return;
    }
    let center_y = row.rect.center().y;
    let pointer_y = ui
        .input(|input| input.pointer.interact_pos().map(|pos| pos.y))
        .unwrap_or(center_y);
    let line_y = if pointer_y < center_y {
        row.rect.top()
    } else {
        row.rect.bottom()
    };
    let selection_stroke =
        egui::Stroke::new(DROP_TARGET_STROKE_WIDTH, ui.visuals().selection.bg_fill);
    ui.painter()
        .hline(row.rect.x_range(), line_y, selection_stroke);
}

/// Return a copy of `ids` with the entry at `from` moved so it lands at index
/// `to`. Out-of-range indices are clamped, so callers can pass a raw drop slot
/// or a typed priority without extra bounds checks.
pub(in crate::ui::views) fn move_in_list(ids: &[String], from: usize, to: usize) -> Vec<String>
{
    let mut ids = ids.to_vec();
    if from >= ids.len()
    {
        return ids;
    }
    let item = ids.remove(from);
    let to = to.min(ids.len());
    ids.insert(to, item);
    return ids;
}
