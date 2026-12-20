//! Compatibility facade for the extracted GTA SA save codec crate.
//!
//! Save metadata extraction and bounded derived editing live in
//! `sa-mod-manager-gta-sa-save`; this module maps its error type onto the
//! manager's `AppError` so callers keep one error surface. A generic core build
//! without the default `gta-sa-save` feature reports the capability
//! unavailable instead of compiling the game save codec crate.

use crate::prelude::*;

#[cfg(feature = "gta-sa-save")]
pub(crate) use sa_mod_manager_gta_sa_save::{
    SaSaveDocument, SaSaveEditReport, SaSaveInfo, SaveMetadata,
};
#[cfg(all(test, feature = "gta-sa-save"))]
pub(crate) use sa_mod_manager_gta_sa_save::sample_save_bytes;

#[cfg(not(feature = "gta-sa-save"))]
mod unavailable
{
    use crate::prelude::{Path, Serialize};

    #[derive(Clone, Debug, Serialize, serde::Deserialize)]
    pub(crate) struct SaveMetadata
    {
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) slot: Option<u8>,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) name: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) money: Option<i64>,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) missions: Option<u32>,
        pub(crate) checksum_ok: bool,
    }

    #[derive(Clone, Debug, Serialize)]
    pub(crate) struct SaSaveInfo
    {
        pub(crate) file: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) slot: Option<u8>,
        pub(crate) bytes: usize,
        pub(crate) checksum_ok: bool,
        pub(crate) block_markers: usize,
        pub(crate) version: u32,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) save_name: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) money: Option<i64>,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) mission_count: Option<u32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) on_mission_address: Option<u32>,
        pub(crate) confidence: Vec<String>,
    }

    #[derive(Clone, Debug, Serialize)]
    pub(crate) struct SaSaveEditReport
    {
        pub(crate) source: String,
        pub(crate) output: String,
        pub(crate) source_sha256: String,
        pub(crate) output_sha256: String,
        pub(crate) changes: Vec<String>,
    }

    pub(crate) struct SaSaveDocument;

    fn unsupported() -> crate::prelude::AppError
    {
        return crate::prelude::AppError::Usage(
            "GTA SA save support is not available in this build".to_string(),
        );
    }

    impl SaSaveDocument
    {
        pub(crate) fn name(&self) -> &str
        {
            return "";
        }

        pub(crate) fn money(&self) -> i64
        {
            return 0;
        }

        pub(crate) fn set_name(&mut self, _name: &str) -> Result<(), crate::prelude::AppError>
        {
            return Err(unsupported());
        }

        pub(crate) fn set_money(&mut self, _money: i64) -> Result<(), crate::prelude::AppError>
        {
            return Err(unsupported());
        }

        pub(crate) fn write_derived(
            &self,
            _output: &Path,
        ) -> Result<SaSaveEditReport, crate::prelude::AppError>
        {
            return Err(unsupported());
        }
    }
}

#[cfg(not(feature = "gta-sa-save"))]
pub(crate) use self::unavailable::{
    SaSaveDocument, SaSaveEditReport, SaSaveInfo, SaveMetadata,
};

#[cfg(feature = "gta-sa-save")]
fn map_error(error: sa_mod_manager_gta_sa_save::SaveError) -> AppError
{
    return AppError::from(error);
}

#[cfg(feature = "gta-sa-save")]
fn compiled_save_codec_enabled() -> bool
{
    return crate::capabilities::compiled_save_codec_declared();
}

#[cfg(feature = "gta-sa-save")]
fn ensure_compiled_save_codec() -> Result<(), AppError>
{
    if !compiled_save_codec_enabled()
    {
        return Err(AppError::Usage(
            "no loaded package enables the compiled GTA SA save codec".to_string(),
        ));
    }
    return Ok(());
}

#[cfg(not(feature = "gta-sa-save"))]
fn unsupported() -> AppError
{
    return AppError::Usage("GTA SA save support is not available in this build".to_string());
}

#[cfg(feature = "gta-sa-save")]
pub(crate) fn inspect_save_file(path: &Path) -> Result<SaSaveInfo, AppError>
{
    ensure_compiled_save_codec()?;
    return sa_mod_manager_gta_sa_save::inspect_save_file(path).map_err(map_error);
}

#[cfg(not(feature = "gta-sa-save"))]
pub(crate) fn inspect_save_file(_path: &Path) -> Result<SaSaveInfo, AppError>
{
    return Err(unsupported());
}

#[cfg(feature = "gta-sa-save")]
pub(crate) fn inspect_save_metadata(path: &Path) -> Option<SaveMetadata>
{
    if !compiled_save_codec_enabled()
    {
        return None;
    }
    return sa_mod_manager_gta_sa_save::inspect_save_metadata(path);
}

#[cfg(not(feature = "gta-sa-save"))]
pub(crate) fn inspect_save_metadata(_path: &Path) -> Option<SaveMetadata>
{
    return None;
}

#[cfg(feature = "gta-sa-save")]
pub(crate) fn open_save_document(path: &Path) -> Result<SaSaveDocument, AppError>
{
    ensure_compiled_save_codec()?;
    return sa_mod_manager_gta_sa_save::open_save_document(path).map_err(map_error);
}

#[cfg(not(feature = "gta-sa-save"))]
pub(crate) fn open_save_document(_path: &Path) -> Result<SaSaveDocument, AppError>
{
    return Err(unsupported());
}
