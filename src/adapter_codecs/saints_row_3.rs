#![cfg_attr(not(test), allow(dead_code))]
//! Saints Row: The Third codecs wrapper around the Volition codec crate.

use crate::capabilities::world_map::MapImage;
use crate::prelude::AppError;
use crate::prelude::Path;

pub(crate) struct SaintsRow3Codecs
{
    inner: sa_mod_manager_volition_codecs::saints_row_3::SaintsRow3Codecs,
}

impl SaintsRow3Codecs
{
    pub(crate) fn new() -> Self
    {
        return Self {
            inner: sa_mod_manager_volition_codecs::saints_row_3::SaintsRow3Codecs::new(),
        };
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
