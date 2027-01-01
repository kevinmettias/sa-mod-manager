//! Keep detail across zoom levels and prepare a few tiles in the direction of travel.

use super::{MapPicture, MapTextures, PAINTERS, TILE_SIDE, TileKey, TilePlacement, without_border};
use super::super::map_tiles::TileInstance;
use eframe::egui::{self, Pos2, Rect, pos2};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A wheel flick can cross several levels before a single render finishes.
/// Saved tiles stay immediate, including those at intermediate levels.
const ZOOM_SETTLE: Duration = Duration::from_millis(60);

#[derive(Default)]
pub(super) struct Motion
{
    previous: Option<Rect>,
    level: Option<usize>,
    changed: Option<Instant>,
    next: Vec<TileKey>,
    asked: BTreeSet<TileKey>,
}

impl Motion
{
    fn focus(&mut self, level: usize, now: Instant) -> bool
    {
        if self.level.replace(level).is_some_and(|previous| return previous != level)
        {
            self.changed = Some(now);
        }
        return self.changed.is_some_and(|changed| return now.saturating_duration_since(changed) < ZOOM_SETTLE);
    }
}

impl MapTextures
{
    pub(crate) fn focus_level(&mut self, context: &egui::Context, level: usize)
    {
        self.settling = self.motion.focus(level, Instant::now());
        if self.settling
        {
            context.request_repaint_after(ZOOM_SETTLE);
        }
    }

    /// Zooming out, a previous tile may cover only a quarter of the new one.
    /// Draw such pieces over the preview until the requested tile is ready.
    pub(crate) fn keep_detail(&mut self, key: TileKey, instances: &mut Vec<TileInstance>)
    {
        if self.before.is_none() && !self.tiles.contains_key(&key)
        {
            self.children(key, 2, 1.0, instances);
        }
    }

    fn children(&mut self, (level, column, row): TileKey, depth: usize, scale: f32, instances: &mut Vec<TileInstance>)
    {
        if depth == 0 || level == 0
        {
            return;
        }
        let scale = scale * 0.5;
        for down in 0..2
        {
            for across in 0..2
            {
                let x = column.saturating_mul(2).saturating_add(across);
                let y = row.saturating_mul(2).saturating_add(down);
                let child = (level.saturating_sub(1), x, y);
                let Some(tile) = self.tiles.get_mut(&child) else
                {
                    self.children(child, depth.saturating_sub(1), scale, instances);
                    continue;
                };
                tile.last_drawn = self.frame;
                // cast: allow map pixel coordinates fit exactly in a float
                let left = x.saturating_mul(TILE_SIDE) as f32 * scale;
                // cast: allow map pixel coordinates fit exactly in a float
                let top = y.saturating_mul(TILE_SIDE) as f32 * scale;
                // cast: allow a tile holds at most 510 pixels on each side
                let [width, height] = tile.size.map(|side| return side as f32 * scale);
                let rect = [left, top, left + width, top + height];
                let part = TilePlacement { layer: tile.layer, uv: without_border(tile.size, [0.0, 0.0, 1.0]) };
                instances.push(TileInstance::of(rect, part, 1.0));
            }
        }
    }

    /// A small, fixed set per camera movement. Only borrow spare workers after
    /// the visible tiles are sharp. These never count toward loading progress.
    pub(crate) fn look_ahead(&mut self, context: &egui::Context, picture: &Arc<MapPicture>, level: usize, placed: Rect, area: Rect)
    {
        let previous = self.motion.previous.replace(placed);
        let Some(previous) = previous else
        {
            return;
        };
        if previous != placed
        {
            let focus = context.pointer_hover_pos().filter(|point| return area.contains(*point)).unwrap_or(area.center());
            let next = ahead(picture, level, previous, placed, area, focus);
            self.motion.asked.retain(|key| return next.contains(key));
            self.motion.next = next;
        }
        let [ready, total] = self.visible;
        if self.settling || ready != total || total == 0 || total > 56 || self.before.is_some() || picture.detail_failed()
        {
            return;
        }
        let strategy = self.gpu.strategy();
        for &key in &self.motion.next
        {
            if self.tiles.contains_key(&key)
            {
                continue;
            }
            if self.easel.begun.contains_key(&key)
            {
                self.easel.begin(context, picture, key, &mut self.painters, &strategy);
                continue;
            }
            let saved = picture.has_saved_tile(key);
            let busy = self.easel.begun.len().saturating_sub(self.easel.reading.len());
            if !saved && (busy >= PAINTERS / 2 || self.motion.asked.len() >= 2)
            {
                continue;
            }
            if self.easel.has_room(saved) && self.motion.asked.insert(key)
            {
                self.easel.begin_now(context, picture, key, &mut self.painters, &strategy, true);
            }
        }
    }
}

/// The four closest tiles to the zoom anchor on the next level, or a short
/// strip beyond the leading edge of a pan. Never request outside the picture.
fn ahead(picture: &MapPicture, level: usize, previous: Rect, placed: Rect, area: Rect, focus: Pos2) -> Vec<TileKey>
{
    let shift = egui::vec2(previous.left() - placed.left(), previous.top() - placed.top());
    let zoom = (placed.width() - previous.width()).abs() > 0.5;
    let horizontal = shift.x.abs() > shift.y.abs();
    let target = if !zoom
    {
        level
    }
    else if placed.width() > previous.width()
    {
        level.saturating_sub(1).max(picture.finest())
    }
    else
    {
        level.saturating_add(1).min(picture.coarsest())
    };
    if target == picture.coarsest() || (zoom && target == level)
    {
        return Vec::new();
    }
    let [width, height] = picture.level_size(target);
    // cast: allow picture and tile sides fit in a float
    let [w, h] = [width, height].map(|side| return side as f32 / TILE_SIDE as f32);
    let point = |at: Pos2| return pos2((at.x - placed.left()) * w / placed.width(), (at.y - placed.top()) * h / placed.height());
    let center = point(if zoom { focus } else { area.center() });
    let edge = |start: f32, end: f32, motion: f32| return if motion > 0.0 { end.ceil() } else { start.floor() - 1.0 };
    let (start, end) = (point(area.min), point(area.max));
    let offsets = if zoom { [(-1.0, -1.0), (-1.0, 0.0), (0.0, -1.0), (0.0, 0.0)] }
        else { [(-2.0, -2.0), (-1.0, -1.0), (0.0, 0.0), (1.0, 1.0)] };
    let mut tiles = Vec::new();
    for (dx, dy) in offsets
    {
        let mut x = center.x.round() + dx;
        let mut y = center.y.round() + dy;
        if !zoom && horizontal
        {
            x = edge(start.x, end.x, shift.x);
        }
        if !zoom && !horizontal
        {
            y = edge(start.y, end.y, shift.y);
        }
        if x >= 0.0 && y >= 0.0 && x < w && y < h
        {
            // cast: allow the two indices lie within this level
            tiles.push((center.distance_sq(pos2(x + 0.5, y + 0.5)), (target, x as usize, y as usize)));
        }
    }
    tiles.sort_by(|a, b| return a.0.total_cmp(&b.0));
    return tiles.into_iter().map(|(_, key)| return key).collect();
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::capabilities::world_map::MapImage;

    #[test]
    fn only_crossing_levels_defers_new_renders()
    {
        let mut motion = Motion::default();
        let start = Instant::now();
        assert!(!motion.focus(5, start));
        assert!(!motion.focus(5, start));
        assert!(motion.focus(4, start));
        assert!(motion.focus(3, start + ZOOM_SETTLE));
        assert!(!motion.focus(3, start + ZOOM_SETTLE * 2));
    }

    #[test]
    fn a_pan_looks_just_beyond_the_leading_edge_and_zoom_follows_the_pointer()
    {
        let map = MapImage { width: 1024, height: 1024, rgba: vec![255; 1024 * 1024 * 4] };
        let picture = MapPicture::build(&map).expect("picture");
        let level = picture.level_for(2.0);
        let placed = Rect::from_min_max(pos2(0.0, 0.0), pos2(2048.0, 2048.0));
        let area = Rect::from_min_max(pos2(550.0, 550.0), pos2(950.0, 950.0));
        let pan = |dx| return ahead(&picture, level, placed.translate(egui::vec2(dx, 0.0)), placed, area, area.center());
        assert!(pan(50.0).iter().all(|&(_, x, _)| return x == 2));
        assert_eq!(pan(-50.0).first(), Some(&(level, 0, 1)));
        let zoom = ahead(&picture, level, area, placed, area, pos2(900.0, 900.0));
        assert_eq!(zoom.first(), Some(&(level - 1, 3, 3)));
    }
}
