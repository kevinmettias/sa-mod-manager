#![cfg_attr(not(test), allow(dead_code))]
//! GTA SA's codecs: radar tiles from `models/gta3.img` and collectible
//! positions from the install's files.

mod positions;
mod radar;

use crate::capabilities::world_map::MapImage;
use crate::prelude::{AppError, Path};

pub(crate) struct GtaSaCodecs
{
    _private: (),
}

impl GtaSaCodecs
{
    pub(crate) fn new() -> Self
    {
        return Self { _private: () };
    }

    pub(crate) fn radar_source_identity(
        &self,
        install_root: &Path,
        grid: Option<[usize; 2]>,
    ) -> Result<Option<String>, AppError>
    {
        return radar::source_identity(install_root, grid);
    }

    pub(crate) fn radar_image(
        &self,
        install_root: &Path,
        grid: Option<[usize; 2]>,
    ) -> Result<Option<MapImage>, AppError>
    {
        return radar::radar_image(install_root, grid);
    }

    pub(crate) fn knows_position_codec(&self, codec_id: &str) -> bool
    {
        return positions::knows_position_codec(codec_id);
    }

    pub(crate) fn position_source_identity(
        &self,
        install_root: &Path,
    ) -> Result<Option<String>, AppError>
    {
        return positions::source_identity(install_root);
    }

    pub(crate) fn marker_positions(
        &self,
        codec_id: &str,
        install_root: &Path,
    ) -> Result<Option<Vec<[f64; 2]>>, AppError>
    {
        return positions::marker_positions(codec_id, install_root);
    }
}
