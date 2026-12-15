#![cfg_attr(not(test), allow(dead_code))]
//! Saints Row: The Third codecs: VPP_PC v6 interface archive and the
//! GEKV v13 DXT1 pause-map texture.

mod peg;
mod vpp;
#[cfg(test)]
mod tests;

use crate::capabilities::world_map::MapImage;
use crate::prelude::AppError;
use crate::prelude::Path;

pub(crate) struct SaintsRow3Codecs
{
    _private: (),
}

impl SaintsRow3Codecs
{
    pub(crate) fn new() -> Self
    {
        return Self { _private: () };
    }

    pub(crate) fn map_image(
        &self,
        install_root: &Path,
        name: Option<&str>,
    ) -> Result<Option<MapImage>, AppError>
    {
        let Some(name) = name else
        {
            return Err(AppError::Usage(
                "image codec `saints-row-3.vbm-pc` needs a `name` in world-map.toml".to_string(),
            ));
        };
        return peg::map_image(install_root, name);
    }

    pub(crate) fn texture_source_identity(
        &self,
        install_root: &Path,
        name: Option<&str>,
    ) -> Result<String, AppError>
    {
        let Some(name) = name else
        {
            return Err(AppError::Usage(
                "image codec `saints-row-3.vbm-pc` needs a `name` in world-map.toml".to_string(),
            ));
        };
        return peg::texture_source_identity(install_root, name);
    }
}
