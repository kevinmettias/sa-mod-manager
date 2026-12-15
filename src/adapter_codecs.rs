#![cfg_attr(not(test), allow(dead_code))]
//! Code families package data cannot express (MM-D19, OD1): the interim
//! registry value the host builds at startup and passes to the generic
//! engines. There is no global or static lookup.

pub(crate) mod gta_sa;
pub(crate) mod volition_texture;
pub(crate) mod gta_v;
pub(crate) mod saints_row_2;
pub(crate) mod saints_row_3;

use crate::capabilities::world_map::MapImage;
use crate::prelude::{AppError, Path};

/// The codec set value passed to the capability engines.
pub(crate) struct CodecSet
{
    gta_sa: gta_sa::GtaSaCodecs,
    gta_v: gta_v::GtaVCodecs,
    saints_row_2: saints_row_2::SaintsRow2Codecs,
    saints_row_3: saints_row_3::SaintsRow3Codecs,
}

impl CodecSet
{
    pub(crate) fn new() -> Self
    {
        return Self {
            gta_sa: gta_sa::GtaSaCodecs::new(),
            gta_v: gta_v::GtaVCodecs::new(),
            saints_row_2: saints_row_2::SaintsRow2Codecs::new(),
            saints_row_3: saints_row_3::SaintsRow3Codecs::new(),
        };
    }

    /// Item names read by a codec from one effective game file.
    pub(crate) fn item_names(
        &self,
        codec_id: &str,
        install_root: &Path,
        file: &str,
        prefix: &str,
    ) -> Result<Option<Vec<(String, String)>>, AppError>
    {
        if self.saints_row_2.knows_item_codec(codec_id)
        {
            return self.saints_row_2.item_names(codec_id, install_root, file, prefix);
        }
        return Ok(None);
    }

    /// Content identity of a codec's source files, when available.
    pub(crate) fn source_identity(
        &self,
        codec_id: &str,
        install_root: &Path,
        grid: Option<[usize; 2]>,
        name: Option<&str>,
    ) -> Result<Option<String>, AppError>
    {
        if codec_id == "gta-sa.radar-tiles"
        {
            return self.gta_sa.radar_source_identity(install_root, grid);
        }
        if self.gta_sa.knows_position_codec(codec_id)
        {
            return self.gta_sa.position_source_identity(install_root);
        }
        if codec_id == "saints-row-2.cts-navpoints"
        {
            return self
                .saints_row_2
                .file_source_identity(install_root, "cds_sr2_city.cts")
                .map(Some);
        }
        if codec_id == "saints-row-2.cds-positions"
        {
            return self
                .saints_row_2
                .file_source_identity(install_root, "cds_sr2_city.cts")
                .map(Some);
        }
        if codec_id == "saints-row-2.peg-pc"
        {
            return self
                .saints_row_2
                .texture_source_identity(install_root, name)
                .map(Some);
        }
        if codec_id == "saints-row-3.vbm-pc"
        {
            return self
                .saints_row_3
                .texture_source_identity(install_root, name)
                .map(Some);
        }
        return Ok(None);
    }

    /// Decode the map image a codec reads from the install's own files.
    pub(crate) fn map_image(
        &self,
        codec_id: &str,
        install_root: &Path,
        grid: Option<[usize; 2]>,
        name: Option<&str>,
    ) -> Result<Option<MapImage>, AppError>
    {
        if codec_id == "gta-sa.radar-tiles"
        {
            return self.gta_sa.radar_image(install_root, grid);
        }
        if codec_id == "saints-row-2.peg-pc"
        {
            return self.saints_row_2.map_image(install_root, name);
        }
        if codec_id == "saints-row-3.vbm-pc"
        {
            return self.saints_row_3.map_image(install_root, name);
        }
        return Ok(None);
    }

    /// Decode a save body for codecs that wrap an encrypted save format.
    pub(crate) fn decrypt_save(
        &self,
        codec_id: &str,
        install_root: &Path,
        bytes: &[u8],
    ) -> Result<Option<Vec<u8>>, AppError>
    {
        if codec_id == "gta-v.save"
        {
            return self.gta_v.decrypt_save(install_root, bytes).map(Some);
        }
        return Ok(None);
    }

    /// Read marker world positions in progress-item order.
    pub(crate) fn marker_positions(
        &self,
        codec_id: &str,
        install_root: &Path,
    ) -> Result<Option<Vec<[f64; 2]>>, AppError>
    {
        if self.gta_sa.knows_position_codec(codec_id)
        {
            return self.gta_sa.marker_positions(codec_id, install_root);
        }
        if codec_id.starts_with("saints-row-2.")
        {
            return self.saints_row_2.marker_positions(codec_id, install_root);
        }
        return Ok(None);
    }
}
