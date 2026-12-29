#![cfg_attr(not(test), allow(dead_code))]
//! The generic world-map engine (G9): world-to-image transforms,
//! marker models, the ways between them, a user's own map files and the
//! debounced save watcher.

pub mod calibration;
mod areas;
mod boundary;
mod closed;
pub mod drawing;
mod explored;
mod heights;
mod live;
pub mod icons;
pub mod measures;
pub mod model;
mod numbered_places;
pub mod own_files;
pub mod pins;
mod places;
mod record_items;
pub mod regions;
pub mod roads;
pub mod route;
pub mod satellite;
pub mod schema;
pub mod tally;
mod territories;
pub mod transform;
pub mod useful_places;
pub mod watcher;
#[cfg(test)]
mod tests;

/// A decoded map image.
#[derive(Clone, Debug)]
pub struct MapImage
{
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Where one checklist item, or one place that is no item, is in the game world.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MarkerPosition
{
    /// The checklist item's id, when the game files name the item. Without it
    /// the position's place in the list says which item it is.
    pub id: Option<String>,
    pub world: [f64; 2],
    /// How high it lies in the world, when the game files say so.
    pub height: Option<f64>,
    /// Where it ends, such as the landing of a jump.
    pub end: Option<[f64; 2]>,
    /// The number by which a save tells it from the other places of the same item.
    pub number: Option<i64>,
    /// What the player calls this one place, and what there is to know of it.
    pub name: Option<String>,
    pub note: Option<String>,
}

/// A district of the game world: one polygon. A district in several parts has
/// as many entries of the same name.
#[derive(Clone, Debug, PartialEq)]
pub struct NamedArea
{
    pub name: String,
    /// The city, the county or the borough it is a part of, where that is said.
    pub region: Option<String>,
    pub outline: Vec<[f64; 2]>,
}

pub use self::areas::DistrictPlace;
pub use self::boundary::AreaGround;
pub use self::heights::PlaceHeights;
pub use self::closed::{ClosedArea, Danger, Opening, closed_in};
pub use self::numbered_places::{ChosenBy, NumberedPlaces, PlaceNumbers};
pub use self::live::{LiveCounts, LivePlayer, LiveProgram, ProgramMemory};
pub use self::explored::{Explored, ExploredPart, ExploredParts, ExploredSquares};
pub(crate) use self::model::district_in_words;
pub use self::model::{
    ChecklistPlaces, ChecklistPlacesRequest, Grounded, MapMarker, MarkerState, PlayerPlace, WorldMapModel,
    load_world_map_model, nearest_player, player_places,
};
pub(crate) use self::territories::parse_color;
pub use self::territories::{Gang, Territories, Territory};
#[cfg(test)]
pub(crate) use self::model::Landmarks;
