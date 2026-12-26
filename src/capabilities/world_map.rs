#![cfg_attr(not(test), allow(dead_code))]
//! The generic world-map engine (G9): world-to-image transforms, the
//! content-addressed tile cache, marker models and the debounced save watcher.

pub(crate) mod cache;
pub(crate) mod calibration;
pub(crate) mod model;
pub(crate) mod schema;
pub(crate) mod transform;
pub(crate) mod watcher;
#[cfg(test)]
mod tests;

/// A decoded map image.
#[derive(Clone, Debug)]
pub(crate) struct MapImage
{
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Where one checklist item is in the game world.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MarkerPosition
{
    /// The checklist item's id, when the game files name the item. Without it
    /// the position's place in the list says which item it is.
    pub id: Option<String>,
    pub world: [f64; 2],
}

pub(crate) use self::model::{MapMarker, MarkerState, WorldMapModel, load_world_map_model};
