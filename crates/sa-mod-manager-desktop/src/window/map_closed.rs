//! The closed areas as they lie on the picture.

use eframe::egui::Pos2;
use super::area_part::AreaPart;
use super::map_panel::ShownMap;
use crate::capabilities::world_map::ClosedArea;
use std::sync::Arc;

/// One closed area on the picture, whose places are 0 to 1 on both axes.
pub(crate) struct ClosedShape
{
    pub(crate) area: Arc<ClosedArea>,
    pub(crate) parts: Vec<AreaPart>,
    pub(crate) barriers: Vec<Pos2>,
}

/// The shapes of everything that is closed in the save that is shown.
pub(super) fn closed_shapes(map: &ShownMap) -> Vec<ClosedShape>
{
    let place = |world: &[f64; 2]| return map.place_of(*world);
    return map
        .model
        .closed
        .iter()
        .map(|area| {
            let outlines = area.outlines.iter().map(|outline| return outline.iter().filter_map(place).collect::<Vec<Pos2>>());
            return ClosedShape {
                area: area.clone(),
                parts: outlines.filter_map(AreaPart::new).collect(),
                barriers: area.barriers.iter().filter_map(place).collect(),
            };
        })
        .collect();
}
