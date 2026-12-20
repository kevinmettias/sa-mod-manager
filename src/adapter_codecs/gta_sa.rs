#![cfg_attr(not(test), allow(dead_code))]
//! GTA SA's codecs wrapper around the game-owned codec crate.

use crate::capabilities::world_map::MapImage;
use crate::prelude::{AppError, Path};

pub(crate) struct GtaSaCodecs
{
    inner: sa_mod_manager_gta_sa_codec::GtaSaCodecs,
}

impl GtaSaCodecs
{
    pub(crate) fn new() -> Self
    {
        return Self {
            inner: sa_mod_manager_gta_sa_codec::GtaSaCodecs::new(),
        };
    }

    pub(crate) fn radar_source_identity(
        &self,
        install_root: &Path,
        grid: Option<[usize; 2]>,
    ) -> Result<Option<String>, AppError>
    {
        return self
            .inner
            .radar_source_identity(install_root, grid)
            .map_err(|err| AppError::Usage(err.to_string()));
    }

    pub(crate) fn radar_image(
        &self,
        install_root: &Path,
        grid: Option<[usize; 2]>,
    ) -> Result<Option<MapImage>, AppError>
    {
        return self
            .inner
            .radar_image(install_root, grid)
            .map(|image| {
                image.map(|image| MapImage {
                    width: image.width,
                    height: image.height,
                    rgba: image.rgba,
                })
            })
            .map_err(|err| AppError::Usage(err.to_string()));
    }

    pub(crate) fn knows_position_codec(&self, codec_id: &str) -> bool
    {
        return self.inner.knows_position_codec(codec_id);
    }

    pub(crate) fn position_source_identity(
        &self,
        install_root: &Path,
    ) -> Result<Option<String>, AppError>
    {
        return self
            .inner
            .position_source_identity(install_root)
            .map_err(|err| AppError::Usage(err.to_string()));
    }

    pub(crate) fn marker_positions(
        &self,
        codec_id: &str,
        install_root: &Path,
    ) -> Result<Option<Vec<[f64; 2]>>, AppError>
    {
        return self
            .inner
            .marker_positions(codec_id, install_root)
            .map_err(|err| AppError::Usage(err.to_string()));
    }
}
