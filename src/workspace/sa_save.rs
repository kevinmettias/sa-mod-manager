//! Compatibility facade for the extracted GTA SA save codec crate.
//!
//! Save parsing, field enumeration, presets, state copying and editing live
//! in `sa-mod-manager-gta-sa-save`; this module maps the codec error type onto
//! the manager's `AppError` and supplies the manager's default backup folder.

use crate::prelude::*;

pub(crate) use sa_mod_manager_gta_sa_save::{
    CopyReport, EditChange, EditReport, FieldEntry, FieldKind, PresetInfo, ResolvedField,
    SaSaveDump, SaSaveFile, SaveBlock, enumerate, preset_list,
};
#[cfg(test)]
pub(crate) use sa_mod_manager_gta_sa_save::sample_save_for_editing;

#[cfg(test)]
mod layout_parity;

pub(crate) fn read_save(path: &Path) -> Result<SaSaveFile, AppError>
{
    return sa_mod_manager_gta_sa_save::read_save(path).map_err(AppError::from);
}

pub(crate) fn dump_save(path: &Path) -> Result<SaSaveDump, AppError>
{
    return sa_mod_manager_gta_sa_save::dump_save(path).map_err(AppError::from);
}

pub(crate) fn resolve(save: &SaSaveFile, address: &str) -> Result<ResolvedField, AppError>
{
    return sa_mod_manager_gta_sa_save::resolve(save, address).map_err(AppError::from);
}

pub(crate) fn preset_edits(
    save: &SaSaveFile,
    name: &str,
) -> Result<Vec<(String, String)>, AppError>
{
    return sa_mod_manager_gta_sa_save::preset_edits(save, name).map_err(AppError::from);
}

pub(crate) fn copy_state(
    source_path: &Path,
    target_path: &Path,
    output_path: &Path,
    blocks: &[usize],
    address_prefixes: &[String],
) -> Result<CopyReport, AppError>
{
    return sa_mod_manager_gta_sa_save::copy_state(
        source_path,
        target_path,
        output_path,
        blocks,
        address_prefixes,
    )
    .map_err(AppError::from);
}

/// Where an in-place backup is kept when the caller does not name a directory.
fn default_backup_directory() -> PathBuf
{
    let base = crate::settings::manager_config_directory()
        .unwrap_or_else(std::env::temp_dir);
    return base.join("save-editor-backups");
}

pub(crate) fn edit_save(
    source: &Path,
    output: Option<&Path>,
    backup_dir: Option<&Path>,
    edits: &[(String, String)],
) -> Result<EditReport, AppError>
{
    let default_backup = default_backup_directory();
    return sa_mod_manager_gta_sa_save::edit_save(
        source,
        output,
        backup_dir,
        &default_backup,
        edits,
    )
    .map_err(AppError::from);
}
