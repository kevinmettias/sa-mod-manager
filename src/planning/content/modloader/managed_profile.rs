//! Compatibility facade for the extracted ModLoader managed-profile renderer.

#[cfg(feature = "modloader-ini")]
pub(crate) use sa_mod_manager_modloader_ini::{
    ModLoaderManagedProfileRender, modloader_managed_parent, modloader_managed_profile_name,
    render_modloader_managed_profile,
};

#[cfg(not(feature = "modloader-ini"))]
mod unavailable
{
    use super::super::super::BTreeMap;

    pub(crate) struct ModLoaderManagedProfileRender<'a>
    {
        pub(crate) existing: Option<&'a str>,
        pub(crate) profile: &'a str,
        pub(crate) parent: &'a str,
        pub(crate) limit: i32,
        pub(crate) folder_priorities: &'a BTreeMap<String, i32>,
        pub(crate) ignore_folders: &'a [String],
        pub(crate) ignore_files: &'a [String],
    }

    pub(crate) fn modloader_managed_profile_name(profile_name: &str) -> String
    {
        return format!("SAMM_{profile_name}");
    }

    pub(crate) fn modloader_managed_parent(active: &str) -> String
    {
        return if active.to_ascii_lowercase().starts_with("samm_")
        {
            "Default".to_string()
        }
        else
        {
            active.to_string()
        };
    }

    pub(crate) fn render_modloader_managed_profile(
        _request: ModLoaderManagedProfileRender<'_>,
    ) -> Option<String>
    {
        return None;
    }
}

#[cfg(not(feature = "modloader-ini"))]
pub(crate) use self::unavailable::{
    ModLoaderManagedProfileRender, modloader_managed_parent, modloader_managed_profile_name,
    render_modloader_managed_profile,
};
