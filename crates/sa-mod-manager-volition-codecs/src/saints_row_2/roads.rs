//! The roads of Stilwater, from the lanes the game's traffic drives by. Format and checks:
//! `docs/formats/saints-row-2-packfiles.md`, "Roads".

mod lanes;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

use sa_mod_manager_road_network::Road;

use super::hood_parts::CITY_FILE;
use crate::streets::roads_of;

pub const ROADS_CODEC: &str = "saints-row-2.roads";

/// Every road of the city file that a car can drive on.
///
/// # Errors
///
/// When the file has no lanes, or none that is a road.
pub fn roads(city: &[u8]) -> Result<Vec<Road>, String>
{
    let lanes = lanes::lanes(city).ok_or_else(|| return format!("`{CITY_FILE}` has no lanes in the form that is known"))?;
    let roads = roads_of(&lanes);
    if roads.is_empty()
    {
        return Err(format!("no lane of `{CITY_FILE}` is a road"));
    }
    return Ok(roads);
}
