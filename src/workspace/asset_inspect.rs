//! Compatibility facade for the extracted GTA SA IMG archive crate.
//!
//! The archive inspection, verification and derived transformation
//! implementation lives in `sa-mod-manager-gta-sa-img`; this module maps its
//! error type onto the manager's `AppError` so callers keep one error surface.

use crate::prelude::*;

pub(crate) use sa_mod_manager_gta_sa_img::{
    ImgEntry, ImgEntryReport, ImgInfo, ImgRemoveReport, ImgTransformReport, ImgVerification,
};

pub(crate) fn inspect_img_archive(
    path: &Path,
    limit: usize,
    filter: Option<&str>,
) -> Result<ImgInfo, AppError>
{
    return sa_mod_manager_gta_sa_img::inspect_img_archive(path, limit, filter)
        .map_err(AppError::from);
}

pub(crate) fn extract_img_entry(
    source: &Path,
    entry_name: &str,
    output: &Path,
) -> Result<ImgEntryReport, AppError>
{
    return sa_mod_manager_gta_sa_img::extract_img_entry(source, entry_name, output)
        .map_err(AppError::from);
}

pub(crate) fn replace_img_entry(
    source: &Path,
    entry_name: &str,
    payload: &Path,
    output: &Path,
) -> Result<ImgTransformReport, AppError>
{
    return sa_mod_manager_gta_sa_img::replace_img_entry(source, entry_name, payload, output)
        .map_err(AppError::from);
}

pub(crate) fn remove_img_entry(
    source: &Path,
    entry_name: &str,
    output: &Path,
) -> Result<ImgRemoveReport, AppError>
{
    return sa_mod_manager_gta_sa_img::remove_img_entry(source, entry_name, output)
        .map_err(AppError::from);
}

pub(crate) fn verify_img_archive(path: &Path) -> Result<ImgVerification, AppError>
{
    return sa_mod_manager_gta_sa_img::verify_img_archive(path).map_err(AppError::from);
}
