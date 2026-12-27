//! GTA San Andreas codecs: the radar map in `models/gta3.img`, the places of the
//! checklist's items, the names of the districts, the roads and the closed parts
//! of the map, all read from the install's own files.
//!
//! The readers take their file access as a function, so the sandboxed guest and
//! the tests share them. The format facts are in `docs/formats/`:
//! `gta-sa-radar-map.md` and `gta-sa-progress.md`.

mod archive;
mod areas;
mod barriers;
mod closed_areas;
mod positions;
mod radar;
mod roads;
mod text_file;

use std::fmt;

pub use archive::MAIN_ARCHIVE;
pub use areas::{MapArea, area_sources, map_areas, territory_areas, territory_sources};
pub use barriers::{barrier_file, barrier_positions, is_barrier_codec};
pub use closed_areas::{closed_area_sources, closed_areas};
pub use positions::{MarkerPositions, marker_positions, position_sources};
pub use radar::RadarMap;
pub use roads::{Road, RoadKind, road_sources, roads};

/// A decoded, fully opaque RGBA image.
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
