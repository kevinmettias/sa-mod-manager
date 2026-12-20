//! Compatibility facade for the extracted ModLoader sandbox path helpers.

pub(crate) use sa_mod_manager_modloader_ini::{
    SANDBOXED_ASSET_MIN_SEGMENTS, is_reserved_modloader_folder, is_streamed_by_name,
    modloader_folder, modloader_folder_from_target, modloader_virtual_asset,
};
