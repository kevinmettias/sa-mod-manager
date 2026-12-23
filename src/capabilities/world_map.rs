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

pub(crate) use self::model::{MapMarker, MarkerState, WorldMapModel, load_world_map_model};
