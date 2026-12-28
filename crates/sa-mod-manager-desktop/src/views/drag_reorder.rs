//! Moving a line to another place in a list that has an order: what is carried,
//! where it would land, and the list after the move.

use eframe::egui::{self, Rect, Stroke, pos2, vec2};
use super::cards::floating_frame;
use super::icons::{ICON_SIDE, Icon};
use crate::theme::{self, colors};

/// The mod that is being dragged, by its place in the order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct CarriedMod(pub(super) usize);

/// How near the edge of the list the pointer starts to scroll it, and how fast.
const SCROLL_REACH: f32 = 46.0;
const FASTEST_SCROLL: f32 = 14.0;

/// The gap a carried mod would go into: above the row under the pointer or
/// below it. Gap 0 is above the first mod.
fn gap_at(row: Rect, pointer_y: f32, rank: usize) -> usize
{
    return if pointer_y < row.center().y { rank } else { rank.saturating_add(1) };
}

/// Show where a carried mod would land on this row, and say so once it is let
/// go: from which place, into which gap.
pub(super) fn landing_on(ui: &egui::Ui, row: &egui::Response, rank: usize) -> Option<(usize, usize)>
{
    let carried = row.dnd_hover_payload::<CarriedMod>()?;
    let pointer_y = ui.ctx().pointer_interact_pos().map_or(row.rect.center().y, |pointer| return pointer.y);
    let gap = gap_at(row.rect, pointer_y, rank);
    if place_after_move(carried.0, gap).is_some()
    {
        let line_y = if gap == rank { row.rect.top() - 2.0 } else { row.rect.bottom() + 2.0 };
        let color = colors(ui).accent;
        let painter = ui.painter();
        painter.hline(row.rect.x_range(), line_y, Stroke::new(2.5_f32, color));
        painter.circle_filled(pos2(row.rect.left() + 2.0, line_y), 4.0, color);
    }
    let dropped = row.dnd_release_payload::<CarriedMod>()?;
    return Some((dropped.0, gap));
}

/// The place a mod has once it went from `from` into `gap`; `None` where that
/// leaves it in its place.
pub(super) fn place_after_move(from: usize, gap: usize) -> Option<usize>
{
    if gap == from || gap == from.saturating_add(1)
    {
        return None;
    }
    return Some(if from < gap { gap.saturating_sub(1) } else { gap });
}

/// The name of the carried mod beside the pointer, and the list scrolling on
/// while the pointer is held near its end.
pub(super) fn draw_carried(ui: &mut egui::Ui, name: &str)
{
    let Some(pointer) = ui.ctx().pointer_interact_pos() else
    {
        return;
    };
    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    let area = egui::Area::new(egui::Id::new("carried_mod")).order(egui::Order::Tooltip).interactable(false);
    area.fixed_pos(pos2(pointer.x + 14.0, pointer.y - 18.0)).show(ui.ctx(), |ui| {
        floating_frame(ui).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
            ui.horizontal(|ui| {
                let color = colors(ui).accent;
                Icon::Grip.show(ui, ICON_SIDE, color);
                ui.add(egui::Label::new(theme::strong(ui, name, theme::BODY_SIZE)).extend());
            });
        });
    });
    let speed = scroll_speed(ui.clip_rect(), pointer.y);
    if speed.abs() > f32::EPSILON
    {
        ui.scroll_with_delta(vec2(0.0, speed));
        ui.ctx().request_repaint();
    }
}

/// Points to scroll in one frame: more the nearer the pointer is to the edge.
fn scroll_speed(list: Rect, pointer_y: f32) -> f32
{
    let above = ((list.top() + SCROLL_REACH - pointer_y) / SCROLL_REACH).clamp(0.0, 1.0);
    let below = ((pointer_y - list.bottom() + SCROLL_REACH) / SCROLL_REACH).clamp(0.0, 1.0);
    return (above - below) * FASTEST_SCROLL;
}

/// `ids` with the entry at `from` moved to the place `to`. A place past the end
/// is the last one, so a typed number needs no check before.
pub(super) fn move_in_list(ids: &[String], from: usize, to: usize) -> Vec<String>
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

#[cfg(test)]
mod tests
{
    use super::*;

    fn ids(names: &[&str]) -> Vec<String>
    {
        return names.iter().map(|name| return (*name).to_string()).collect();
    }

    #[test]
    fn a_mod_goes_to_its_new_place_and_the_others_keep_their_order()
    {
        assert_eq!(move_in_list(&ids(&["a", "b", "c"]), 2, 0), ids(&["c", "a", "b"]));
        assert_eq!(move_in_list(&ids(&["a", "b", "c"]), 0, 99), ids(&["b", "c", "a"]));
        assert_eq!(move_in_list(&ids(&["a", "b"]), 7, 0), ids(&["a", "b"]));
    }

    #[test]
    fn dropping_a_mod_beside_itself_moves_nothing()
    {
        assert_eq!(place_after_move(2, 2), None);
        assert_eq!(place_after_move(2, 3), None);
        assert_eq!(place_after_move(2, 0), Some(0));
        // The gap below the fourth mod is the third place once the mod left its own.
        assert_eq!(place_after_move(0, 4), Some(3));
    }

    #[test]
    fn the_list_scrolls_only_near_its_ends()
    {
        let list = Rect::from_min_max(pos2(0.0, 100.0), pos2(300.0, 700.0));
        assert!(scroll_speed(list, 400.0).abs() < f32::EPSILON);
        assert!(scroll_speed(list, 104.0) > 0.0, "up at the top");
        assert!(scroll_speed(list, 698.0) < 0.0, "down at the bottom");
    }
}
