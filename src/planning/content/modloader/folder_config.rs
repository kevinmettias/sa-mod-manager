//! Compatibility facade for the extracted ModLoader ini crate.

#[cfg(feature = "modloader-ini")]
pub(crate) use sa_mod_manager_modloader_ini::{
    FolderConfigEdit, MODLOADER_DEFAULT_PRIORITY_LIMIT, modloader_active_profile,
    modloader_priority_limit, set_folder_config_profile, set_folder_config_value,
};

#[cfg(not(feature = "modloader-ini"))]
mod unavailable
{
    pub(crate) const MODLOADER_DEFAULT_PRIORITY_LIMIT: i32 = 100;

    pub(crate) struct FolderConfigEdit<'a>
    {
        pub(crate) text: &'a str,
        pub(crate) key: &'a str,
        pub(crate) value: &'a str,
    }

    pub(crate) fn modloader_active_profile(_ini: &str) -> String
    {
        return "Default".to_string();
    }

    pub(crate) fn modloader_priority_limit(_ini: &str) -> i32
    {
        return MODLOADER_DEFAULT_PRIORITY_LIMIT;
    }

    pub(crate) fn set_folder_config_profile(text: &str, _profile: &str) -> String
    {
        return text.to_string();
    }

    pub(crate) fn set_folder_config_value(edit: FolderConfigEdit<'_>) -> String
    {
        return edit.text.to_string();
    }
}

#[cfg(not(feature = "modloader-ini"))]
pub(crate) use self::unavailable::{
    FolderConfigEdit, MODLOADER_DEFAULT_PRIORITY_LIMIT, modloader_active_profile,
    modloader_priority_limit, set_folder_config_profile, set_folder_config_value,
};
