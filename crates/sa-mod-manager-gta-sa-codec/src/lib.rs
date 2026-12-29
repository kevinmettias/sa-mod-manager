//! GTA San Andreas codecs: the radar map in `models/gta3.img`, the places of the
//! checklist's items, the names of the districts, the roads, the closed parts of
//! the map and the marks the game puts on it, all read from the install's own
//! files.
//!
//! The readers take their file access as a function, so the sandboxed guest and
//! the tests share them. The format facts are in `docs/formats/`:
//! `gta-sa-radar-map.md`, `gta-sa-progress.md` and `gta-sa-world.md`.

mod archive;
mod areas;
mod barriers;
mod closed_areas;
mod map_icons;
mod model_file;
mod positions;
mod radar;
mod roads;
mod text_file;
mod texture_dictionary;
mod world;

use std::fmt;

pub use archive::MAIN_ARCHIVE;
pub use areas::{MapArea, area_sources, map_areas, territory_areas, territory_sources};
pub use barriers::{barrier_file, barrier_positions, is_barrier_codec};
pub use closed_areas::{closed_area_sources, closed_areas};
pub use map_icons::{ICON_FILE, MapIcon, map_icons};
pub use positions::{
    ACTIVITY_CODEC, ArchivedSources, BURGLARY_HOUSE_CODEC, MarkerPositions, PARKED_VEHICLE_CODEC, VEHICLE_JOB_CODEC,
    activity_positions, parked_vehicle_positions, parked_vehicle_sources,
    activity_sources, burglary_house_positions,
    burglary_house_sources, marker_positions, position_sources, vehicle_job_positions, vehicle_job_sources,
};
pub use radar::RadarMap;
pub use roads::{road_sources, roads};
pub use world::{WORLD_LISTS, model_shapes, model_textures, world, world_sources};

/// A decoded RGBA picture with straight alpha.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapImage
{
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// A GTA SA codec failure with a user-readable reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodecError(String);

impl CodecError
{
    fn new(message: impl Into<String>) -> Self
    {
        return Self(message.into());
    }
}

impl fmt::Display for CodecError
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(&self.0);
    }
}

impl std::error::Error for CodecError {}

fn read_u16(bytes: &[u8], offset: usize) -> Option<u16>
{
    let slice = bytes.get(offset..offset.checked_add(2)?)?;
    return Some(u16::from_le_bytes(slice.try_into().ok()?));
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32>
{
    let slice = bytes.get(offset..offset.checked_add(4)?)?;
    return Some(u32::from_le_bytes(slice.try_into().ok()?));
}

fn read_i32(bytes: &[u8], offset: usize) -> Option<i32>
{
    return read_u32(bytes, offset).map(u32::cast_signed);
}

/// A coordinate; `None` for the bits of no number.
fn read_f32(bytes: &[u8], offset: usize) -> Option<f64>
{
    let number = f32::from_bits(read_u32(bytes, offset)?);
    return number.is_finite().then(|| return f64::from(number));
}
