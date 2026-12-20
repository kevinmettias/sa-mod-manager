#![cfg_attr(not(test), allow(dead_code))]
//! Saints Row 2 codecs wrapper around the Volition codec crate.

use crate::capabilities::world_map::MapImage;
use crate::prelude::{AppError, Path};

#[cfg(test)]
mod vpp
{
    pub(super) use sa_mod_manager_volition_codecs::saints_row_2::vpp::effective_file_source;
}

pub(crate) struct SaintsRow2Codecs
{
    inner: sa_mod_manager_volition_codecs::saints_row_2::SaintsRow2Codecs,
}

impl SaintsRow2Codecs
{
    pub(crate) fn new() -> Self
    {
        return Self {
            inner: sa_mod_manager_volition_codecs::saints_row_2::SaintsRow2Codecs::new(),
        };
    }

    pub(crate) fn knows_item_codec(&self, codec_id: &str) -> bool
    {
        return self.inner.knows_item_codec(codec_id);
    }

    pub(crate) fn item_names(
        &self,
        codec_id: &str,
        install_root: &Path,
        file: &str,
        prefix: &str,
    ) -> Result<Option<Vec<(String, String)>>, AppError>
    {
        return self
            .inner
            .item_names(codec_id, install_root, file, prefix)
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

    pub(crate) fn map_image(
        &self,
        install_root: &Path,
        name: Option<&str>,
    ) -> Result<Option<MapImage>, AppError>
    {
        return self
            .inner
            .map_image(install_root, name)
            .map(|image| {
                image.map(|image| MapImage {
                    width: image.width,
                    height: image.height,
                    rgba: image.rgba,
                })
            })
            .map_err(|err| AppError::Usage(err.to_string()));
    }

    pub(crate) fn file_source_identity(
        &self,
        install_root: &Path,
        file: &str,
    ) -> Result<String, AppError>
    {
        return self
            .inner
            .file_source_identity(install_root, file)
            .map_err(|err| AppError::Usage(err.to_string()));
    }

    pub(crate) fn texture_source_identity(
        &self,
        install_root: &Path,
        name: Option<&str>,
    ) -> Result<String, AppError>
    {
        return self
            .inner
            .texture_source_identity(install_root, name)
            .map_err(|err| AppError::Usage(err.to_string()));
    }
}

#[cfg(test)]
mod tests;
