//! Compatibility facade for the extracted CLEO runtime script inventory crate.

#[cfg(feature = "cleo-runtime")]
use super::cleo_runtime::cleo_layout;
use super::{AppError, Path};

#[cfg(feature = "cleo-runtime")]
pub(crate) use sa_mod_manager_cleo_runtime::script_inventory::{
    SAMPLE_SRTTR_FILE, bundled_plugin_status, cleo_script_version, is_cleo_module, is_pe_image,
};

#[cfg(feature = "cleo-runtime")]
pub(super) fn print_game_script_inventory(game_root: &Path) -> Result<(), AppError>
{
    let layout = cleo_layout(game_root);
    sa_mod_manager_cleo_runtime::script_inventory::print_game_script_inventory(
        game_root,
        layout.as_ref(),
    );
    return Ok(());
}

#[cfg(not(feature = "cleo-runtime"))]
pub(super) fn print_game_script_inventory(_game_root: &Path) -> Result<(), AppError>
{
    return Err(AppError::Usage(
        "CLEO runtime support is not available in this build".to_string(),
    ));
}
