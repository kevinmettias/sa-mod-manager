//! Compatibility facade for the extracted GTA SA save codec crate.
//!
//! Save metadata extraction and bounded derived editing live in
//! `sa-mod-manager-gta-sa-save`; this module maps its error type onto the
//! manager's `AppError` so callers keep one error surface.

use crate::prelude::*;

pub(crate) use sa_mod_manager_gta_sa_save::{
    SaSaveDocument, SaSaveEditReport, SaSaveInfo, SaveMetadata,
};
#[cfg(test)]
pub(crate) use sa_mod_manager_gta_sa_save::sample_save_bytes;

pub(crate) fn inspect_save_file(path: &Path) -> Result<SaSaveInfo, AppError>
{
    return sa_mod_manager_gta_sa_save::inspect_save_file(path).map_err(AppError::from);
}

pub(crate) fn inspect_save_metadata(path: &Path) -> Option<SaveMetadata>
{
    return sa_mod_manager_gta_sa_save::inspect_save_metadata(path);
}

pub(crate) fn open_save_document(path: &Path) -> Result<SaSaveDocument, AppError>
{
    return sa_mod_manager_gta_sa_save::open_save_document(path).map_err(AppError::from);
}
