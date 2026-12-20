//! Compatibility facade for the extracted ModLoader ini crate.

pub(crate) use sa_mod_manager_modloader_ini::{
    FolderConfigEdit, MODLOADER_DEFAULT_PRIORITY_LIMIT, modloader_active_profile,
    modloader_priority_limit, set_folder_config_profile, set_folder_config_value,
};
