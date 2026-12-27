#![cfg_attr(not(test), allow(dead_code))]
//! The generic world-map engine (G9): world-to-image transforms,
//! marker models, a user's own map files and the debounced save watcher.

pub(crate) mod calibration;
mod areas;
pub(crate) mod model;
pub(crate) mod own_files;
pub(crate) mod pins;
mod places;
pub(crate) mod route;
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

/// A district of the game world: one polygon. A district in several parts has
/// as many entries of the same name.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct NamedArea
{
    pub name: String,
    pub outline: Vec<[f64; 2]>,
}

pub(crate) use self::model::{
    ChecklistPlaces, ChecklistPlacesRequest, Grounded, Landmarks, MapMarker, MarkerState, PlayerPlace, WorldMapModel, load_world_map_model, player_places,
};
