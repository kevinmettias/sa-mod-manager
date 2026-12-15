#![cfg_attr(not(test), allow(dead_code))]
//! Saints Row 2 codecs: `.vpp_pc` packfiles, `.cts` navpoints and `.peg_pc`
//! textures read from the install's effective files.

mod cts;
mod peg;
mod vpp;
#[cfg(test)]
mod tests;

use crate::capabilities::world_map::MapImage;
use crate::prelude::{AppError, Path};

pub(crate) struct SaintsRow2Codecs
{
    _private: (),
}

impl SaintsRow2Codecs
{
    pub(crate) fn new() -> Self
    {
        return Self { _private: () };
    }

    pub(crate) fn knows_item_codec(&self, codec_id: &str) -> bool
    {
        return codec_id == "saints-row-2.cts-navpoints";
    }

    pub(crate) fn item_names(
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
        let Some(navpoints) = cts::read_navpoints(install_root, file, prefix)? else
        {
            return Ok(None);
        };
        return Ok(Some(
            navpoints
                .into_iter()
                .map(|navpoint| (navpoint.name.clone(), navpoint.name))
                .collect(),
        ));
    }

    pub(crate) fn marker_positions(
        &self,
        codec_id: &str,
        install_root: &Path,
    ) -> Result<Option<Vec<[f64; 2]>>, AppError>
    {
        if codec_id != "saints-row-2.cds-positions"
        {
            return Ok(None);
        }
        let Some(navpoints) = cts::read_navpoints(install_root, cts::CD_FILE, cts::CD_PREFIX)? else
        {
            return Ok(None);
        };
        return Ok(Some(navpoints.into_iter().map(|navpoint| navpoint.position).collect()));
    }

    pub(crate) fn map_image(&self, install_root: &Path) -> Result<Option<MapImage>, AppError>
    {
        return peg::map_image(install_root);
    }

    pub(crate) fn file_source_identity(
        &self,
        install_root: &Path,
        file: &str,
    ) -> Result<Option<String>, AppError>
    {
        let Some(bytes) = vpp::read_effective_file(install_root, file)? else
        {
            return Ok(None);
        };
        return Ok(Some(sa_mod_manager_content_identity::sha256_bytes(&bytes)));
    }

    pub(crate) fn texture_source_identity(&self, install_root: &Path) -> Result<Option<String>, AppError>
    {
        let Some(name) = peg::find_map_texture_name(install_root)? else
        {
            return Ok(None);
        };
        let Some(bytes) = vpp::read_effective_file(install_root, &name)? else
        {
            return Ok(None);
        };
        return Ok(Some(sa_mod_manager_content_identity::sha256_bytes(&bytes)));
    }
}
