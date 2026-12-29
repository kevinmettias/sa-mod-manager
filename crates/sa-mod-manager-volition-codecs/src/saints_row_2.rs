#![cfg_attr(not(test), allow(dead_code))]
//! Saints Row 2 codecs: `.vpp_pc` packfiles, `.cts` navpoints and `.peg_pc`
//! textures read from the install's effective files.

mod areas;
mod city;
mod city_places;
mod cts;
mod diversion_places;
mod hood_parts;
mod map_icons;
mod peg;
mod roads;
pub mod save_name;
mod start_places;
mod string_table;
mod territories;
mod texture_pack;
pub mod vpp;

pub use areas::{AREA_CODEC, HoodFiles, NamedOutline, map_areas};
pub use city::{CITY_CODEC, CityPart, WORLD_CODEC, city_identity, city_part, city_shapes, city_textures, city_world, world_identity};
pub use city_places::{CITY_PLACE_CODEC, CITY_PLACE_FILES, CityPlace, city_places};
pub use cts::{Navpoint, PICKUPS, PLACEMENT_FILES, PlacementFile, parse_navpoints};
pub use diversion_places::{DIVERSION_CODEC, DIVERSION_FILES, diversion_places};
pub use hood_parts::{CITY_FILE, DISTRICT_TABLE, HOOD_TABLE};
pub use map_icons::{ICON_FILES, MapIcon, map_icons};
pub use peg::HEADER_FORMAT;
pub use roads::{ROADS_CODEC, roads};
pub use start_places::{START_PLACES, StartPlaces, StartTable};
pub use string_table::ENGLISH_TEXT;
pub use territories::{TERRITORY_AREA_CODEC, TERRITORY_CODEC, territory_areas, territory_places};
pub use vpp::{FileSource, parse_vpp_index, read_effective_file_from};
pub(crate) use hood_parts::is_inside;
pub(crate) use territories::middle;
use crate::MapImage;
use crate::prelude::{AppError, Path};

pub struct SaintsRow2Codecs
{
    _private: (),
}

impl SaintsRow2Codecs
{
    pub fn new() -> Self
    {
        return Self { _private: () };
    }

    pub fn knows_item_codec(&self, codec_id: &str) -> bool
    {
        return codec_id == "saints-row-2.cts-navpoints";
    }

    pub fn item_names(
        &self,
        codec_id: &str,
        install_root: &Path,
        file: &str,
        prefix: &str,
    ) -> Result<Option<Vec<(String, String)>>, AppError>
    {
        if codec_id != "saints-row-2.cts-navpoints"
        {
            return Ok(None);
        }
        let navpoints = cts::read_navpoints(install_root, file, prefix)?;
        return Ok(Some(
            navpoints
                .into_iter()
                .map(|navpoint| (navpoint.name.clone(), navpoint.name))
                .collect(),
        ));
    }

    pub fn marker_positions(
        &self,
        codec_id: &str,
        install_root: &Path,
    ) -> Result<Option<Vec<[f64; 2]>>, AppError>
    {
        if codec_id != "saints-row-2.cds-positions"
        {
            return Ok(None);
        }
        let navpoints = cts::read_navpoints(install_root, cts::CD_FILE, cts::CD_PREFIX)?;
        return Ok(Some(navpoints.into_iter().map(|navpoint| navpoint.position).collect()));
    }

    pub fn map_image(
        &self,
        install_root: &Path,
        name: Option<&str>,
    ) -> Result<Option<MapImage>, AppError>
    {
        let Some(name) = name else
        {
            return Err(AppError::Usage(
                "image codec `saints-row-2.peg-pc` needs a `name` in world-map.toml".to_string(),
            ));
        };
        return peg::map_image(install_root, name);
    }

    pub fn file_source_identity(
        &self,
        install_root: &Path,
        file: &str,
    ) -> Result<String, AppError>
    {
        let Some(bytes) = vpp::read_effective_file(install_root, file)? else
        {
            return Err(AppError::Usage(format!(
                "effective file `{file}` was not found in Mods or .vpp_pc archives under {}",
                install_root.display()
            )));
        };
        return Ok(sa_mod_manager_content_identity::sha256_bytes(&bytes));
    }

    pub fn texture_source_identity(
        &self,
        install_root: &Path,
        name: Option<&str>,
    ) -> Result<String, AppError>
    {
        let Some(name) = name else
        {
            return Err(AppError::Usage(
                "image codec `saints-row-2.peg-pc` needs a `name` in world-map.toml".to_string(),
            ));
        };
        return peg::texture_source_identity(install_root, name);
    }
}
