//! The rows of a list that are in sight beside its map. Their places have the whole mark,
//! and the rest of a long list are dots. A list that goes by the distance takes its map
//! along: the map shows where the rows are that are being read.

use eframe::egui::Rect;
use std::collections::HashSet;
use crate::capabilities::world_map::MapMarker;

/// The view stays as long as what is in sight takes this much of it on one of its axes.
const STILL_FILLS: f32 = 0.6;

/// A new view is so much larger than what it has to show, for the rows that come next.
const LARGER: f32 = 1.16;

/// The size of a mark for the room it has, and its limits.
const SHARE_OF_ROOM: f32 = 0.1;
const MARK_SIZES: std::ops::RangeInclusive<f32> = 7.0..=12.0;

/// The rows in sight, by category and item.
pub(in super::super) struct RowsInSight<'a>
{
    pub items: HashSet<(&'a str, &'a str)>,
    /// Whether the map shows where these rows are, and not the whole list.
    pub leads: bool,
}

impl RowsInSight<'_>
{
    pub(super) fn has(&self, marker: &MapMarker) -> bool
    {
        return self.items.contains(&(marker.category.as_str(), marker.item_id.as_str()));
    }
}

/// The part of the picture to show, after `held` was shown before: the same while all that
/// is in sight lies in it and is not lost in it. So the map moves now and then, and not with
/// every row.
pub(super) fn steady_part(held: Option<Rect>, wanted: Rect) -> Rect
{
    let still_fits = |held: &Rect| {
        let fills = wanted.width() >= held.width() * STILL_FILLS || wanted.height() >= held.height() * STILL_FILLS;
        return held.contains_rect(wanted) && fills;
    };
    return held.filter(still_fits).unwrap_or_else(|| return wanted.scale_from_center(LARGER));
}

/// How large each of so many marks is on a map of this area.
pub(super) fn size_of_marks(area: f32, count: usize) -> f32
{
    // cast: allow a map has some thousand marks at the most
    let side = (area / count.max(1) as f32).sqrt();
    // In whole points, so that they do not grow and shrink with every row that goes by.
    return (side * SHARE_OF_ROOM).round().clamp(*MARK_SIZES.start(), *MARK_SIZES.end());
}

#[cfg(test)]
mod tests
{
    use super::*;
    use eframe::egui::pos2;

    fn part(left: f32, top: f32, right: f32, bottom: f32) -> Rect
    {
        return Rect::from_min_max(pos2(left, top), pos2(right, bottom));
    }

    #[test]
    fn the_map_waits_until_the_rows_leave_it_or_are_lost_in_it()
    {
        let first = steady_part(None, part(0.4, 0.4, 0.6, 0.6));
        assert!(first.contains_rect(part(0.39, 0.39, 0.61, 0.61)), "there is room for what comes next: {first:?}");
        assert_eq!(steady_part(Some(first), part(0.39, 0.42, 0.61, 0.5)), first, "all of it is in sight");
        let further = steady_part(Some(first), part(0.3, 0.4, 0.6, 0.6));
        assert!(further.contains_rect(part(0.3, 0.4, 0.6, 0.6)), "{further:?}");
        let closer = steady_part(Some(first), part(0.5, 0.5, 0.55, 0.55));
        assert!(closer.width() < first.width() / 2.0, "{closer:?}");
    }

    #[test]
    fn fewer_marks_are_larger()
    {
        let sizes = [600, 60, 30, 1, 0].map(|count| return size_of_marks(300_000.0, count));
        assert_eq!(sizes, [7.0, 7.0, 10.0, 12.0, 12.0]);
    }
}
