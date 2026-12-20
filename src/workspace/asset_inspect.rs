//! Compatibility facade for the extracted GTA SA IMG archive crate.
//!
//! The archive inspection, verification and derived transformation
//! implementation lives in `sa-mod-manager-gta-sa-img`; this module maps its
//! error type onto the manager's `AppError` so callers keep one error surface.
//! A generic core build without the default `game-support` feature reports the
//! capability unavailable instead of compiling the game archive crate.

use crate::prelude::*;

#[cfg(feature = "game-support")]
pub(crate) use sa_mod_manager_gta_sa_img::{
    ImgEntry, ImgEntryReport, ImgInfo, ImgRemoveReport, ImgTransformReport, ImgVerification,
};

#[cfg(not(feature = "game-support"))]
mod unavailable
{
    use crate::prelude::Serialize;

    #[derive(Clone, Debug, Serialize)]
    pub(crate) struct ImgEntry
    {
        pub(crate) name: String,
        pub(crate) offset_sectors: u32,
        pub(crate) streaming_sectors: u16,
        pub(crate) archive_sectors: u16,
        pub(crate) bytes: u64,
        pub(crate) out_of_bounds: bool,
    }

    #[derive(Clone, Debug, Serialize)]
    pub(crate) struct ImgInfo
    {
        pub(crate) file: String,
        pub(crate) file_bytes: u64,
        pub(crate) entries: u32,
        pub(crate) total_entry_bytes: u64,
        pub(crate) out_of_bounds: u32,
        pub(crate) matched: usize,
        pub(crate) listed: usize,
        pub(crate) filter: Option<String>,
        pub(crate) sample: Vec<ImgEntry>,
    }

    #[derive(Clone, Debug, Serialize)]
    pub(crate) struct ImgEntryReport
    {
        pub(crate) source: String,
        pub(crate) output: String,
        pub(crate) entry: String,
        pub(crate) bytes: u64,
        pub(crate) sha256: String,
    }

    #[derive(Clone, Debug, Serialize)]
    pub(crate) struct ImgTransformReport
    {
        pub(crate) source: String,
        pub(crate) output: String,
        pub(crate) source_sha256: String,
        pub(crate) output_sha256: String,
        pub(crate) entry: String,
        pub(crate) replaced: bool,
        pub(crate) entries: u32,
        pub(crate) payload_bytes: u64,
        pub(crate) payload_sha256: String,
        pub(crate) sectors: u16,
    }

    #[derive(Clone, Debug, Serialize)]
    pub(crate) struct ImgRemoveReport
    {
        pub(crate) source: String,
        pub(crate) output: String,
        pub(crate) source_sha256: String,
        pub(crate) output_sha256: String,
        pub(crate) entry: String,
        pub(crate) entries: u32,
    }

    #[derive(Clone, Debug, Serialize)]
    pub(crate) struct ImgVerification
    {
        pub(crate) file: String,
        pub(crate) file_bytes: u64,
        pub(crate) entries: usize,
        pub(crate) valid: bool,
        pub(crate) out_of_bounds: Vec<String>,
        pub(crate) empty_names: Vec<usize>,
        pub(crate) duplicate_names: Vec<String>,
        pub(crate) overlaps: Vec<String>,
        pub(crate) notes: Vec<String>,
    }
}

#[cfg(not(feature = "game-support"))]
pub(crate) use self::unavailable::{
    ImgEntry, ImgEntryReport, ImgInfo, ImgRemoveReport, ImgTransformReport, ImgVerification,
};

#[cfg(feature = "game-support")]
fn map_error(error: sa_mod_manager_gta_sa_img::ImgError) -> AppError
{
    return AppError::from(error);
}

#[cfg(feature = "game-support")]
fn ensure_compiled_img_archive() -> Result<(), AppError>
{
    if !crate::capabilities::compiled_img_archive_declared()
    {
        return Err(AppError::Usage(
            "no loaded package enables the compiled GTA SA IMG archive codec".to_string(),
        ));
    }
    return Ok(());
}

#[cfg(not(feature = "game-support"))]
fn unsupported() -> AppError
{
    return AppError::Usage("IMG archive support is not available in this build".to_string());
}

#[cfg(feature = "game-support")]
pub(crate) fn inspect_img_archive(
    path: &Path,
    limit: usize,
    filter: Option<&str>,
) -> Result<ImgInfo, AppError>
{
    ensure_compiled_img_archive()?;
    return sa_mod_manager_gta_sa_img::inspect_img_archive(path, limit, filter)
        .map_err(map_error);
}

#[cfg(not(feature = "game-support"))]
pub(crate) fn inspect_img_archive(
    _path: &Path,
    _limit: usize,
    _filter: Option<&str>,
) -> Result<ImgInfo, AppError>
{
    return Err(unsupported());
}

#[cfg(feature = "game-support")]
pub(crate) fn extract_img_entry(
    source: &Path,
    entry_name: &str,
    output: &Path,
) -> Result<ImgEntryReport, AppError>
{
    ensure_compiled_img_archive()?;
    return sa_mod_manager_gta_sa_img::extract_img_entry(source, entry_name, output)
        .map_err(map_error);
}

#[cfg(not(feature = "game-support"))]
pub(crate) fn extract_img_entry(
    _source: &Path,
    _entry_name: &str,
    _output: &Path,
) -> Result<ImgEntryReport, AppError>
{
    return Err(unsupported());
}

#[cfg(feature = "game-support")]
pub(crate) fn replace_img_entry(
    source: &Path,
    entry_name: &str,
    payload: &Path,
    output: &Path,
) -> Result<ImgTransformReport, AppError>
{
    ensure_compiled_img_archive()?;
    return sa_mod_manager_gta_sa_img::replace_img_entry(source, entry_name, payload, output)
        .map_err(map_error);
}

#[cfg(not(feature = "game-support"))]
pub(crate) fn replace_img_entry(
    _source: &Path,
    _entry_name: &str,
    _payload: &Path,
    _output: &Path,
) -> Result<ImgTransformReport, AppError>
{
    return Err(unsupported());
}

#[cfg(feature = "game-support")]
pub(crate) fn remove_img_entry(
    source: &Path,
    entry_name: &str,
    output: &Path,
) -> Result<ImgRemoveReport, AppError>
{
    ensure_compiled_img_archive()?;
    return sa_mod_manager_gta_sa_img::remove_img_entry(source, entry_name, output)
        .map_err(map_error);
}

#[cfg(not(feature = "game-support"))]
pub(crate) fn remove_img_entry(
    _source: &Path,
    _entry_name: &str,
    _output: &Path,
) -> Result<ImgRemoveReport, AppError>
{
    return Err(unsupported());
}

#[cfg(feature = "game-support")]
pub(crate) fn verify_img_archive(path: &Path) -> Result<ImgVerification, AppError>
{
    ensure_compiled_img_archive()?;
    return sa_mod_manager_gta_sa_img::verify_img_archive(path).map_err(map_error);
}

#[cfg(not(feature = "game-support"))]
pub(crate) fn verify_img_archive(_path: &Path) -> Result<ImgVerification, AppError>
{
    return Err(unsupported());
}
