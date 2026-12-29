#![cfg_attr(not(test), allow(dead_code))]
//! Saints Row: The Third codecs: VPP_PC v6 interface archives, of the original
//! game and of the Remastered, and the GEKV v13 pause-map texture.

mod city;
mod city_files;
mod city_things;
mod hood_tree;
mod peg;
mod original;
mod remastered;
pub mod roads;
mod string_table;
#[cfg(test)]
mod test_archives;
pub mod vpp;
pub mod world;
mod zone_objects;

pub use city::{City, CityPlace, Spot};
pub use city_things::{CityThing, city_things};
pub(crate) use original::unpack_zlib;
pub use city_files::{CityFiles, city_identity, read_city};
pub use vpp::{parse_vpp6_index, read_vpp6_entry_from};
use crate::MapImage;
use crate::prelude::AppError;
use crate::prelude::Path;

pub struct SaintsRow3Codecs
{
    _private: (),
}

impl SaintsRow3Codecs
{
    pub fn new() -> Self
    {
        return Self { _private: () };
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
                "image codec `saints-row-3-saves.vbm-pc` needs a `name` in world-map.toml".to_string(),
            ));
        };
        return peg::map_image(install_root, name);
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
                "image codec `saints-row-3-saves.vbm-pc` needs a `name` in world-map.toml".to_string(),
            ));
        };
        return peg::texture_source_identity(install_root, name);
    }
}
