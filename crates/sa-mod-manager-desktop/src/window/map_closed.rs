//! The closed areas as they lie on the picture. One that reaches over the water ends
//! at the coast: the boxes a game gives for it would be all one sees of the sea.

use eframe::egui::{Color32, Pos2};
use super::area_part::AreaPart;
use super::map_panel::ShownMap;
use super::coast::parts_ashore;
use crate::capabilities::world_map::ClosedArea;
use std::sync::Arc;

/// One closed area on the picture, whose places are 0 to 1 on both axes.
pub(crate) struct ClosedShape
{
    pub(crate) area: Arc<ClosedArea>,
    /// The ground of each lies on the right of its sides.
    pub(crate) parts: Vec<AreaPart>,
    pub(crate) barriers: Vec<Pos2>,
    /// How the map looks under it, on average.
    pub(crate) ground: Option<Color32>,
}

/// The shapes of everything that is closed in the save that is shown.
pub(super) fn closed_shapes(map: &ShownMap) -> Vec<ClosedShape>
{
    let place = |world: &[f64; 2]| return map.place_of(*world);
    // Only a map with something closed has to know its coast.
    let coast = map.picture.as_ref().filter(|_| return !map.model.closed.is_empty()).and_then(|picture| return picture.coast());
    return map
        .model
        .closed
        .iter()
        .map(|area| {
            let outlines: Vec<Vec<Pos2>> = area.outlines.iter().map(|outline| return outline.iter().filter_map(place).collect()).collect();
            let parts = parts_ashore(coast, outlines);
            return ClosedShape {
                area: area.clone(),
                ground: map.picture.as_ref().and_then(|picture| return picture.color_within(&parts)),
                parts,
                barriers: area.barriers.iter().filter_map(place).collect(),
            };
        })
        .collect();
}
