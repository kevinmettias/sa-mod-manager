//! ModLoader priority reads and compatibility re-exports for the extracted ini parser.

use super::{
    Path, modloader_active_profile, modloader_managed_profile_name, read_modloader_ini,
    ini_sections,
};
#[cfg(feature = "modloader-ini")]
pub(crate) use sa_mod_manager_modloader_ini::{
    MODLOADER_BUILTIN_DEFAULT_PRIORITY, ModLoaderPriorities, parse_modloader_priorities,
    parse_modloader_priorities_for,
};

#[cfg(not(feature = "modloader-ini"))]
mod unavailable
{
    use std::collections::BTreeMap;

    pub(crate) const MODLOADER_BUILTIN_DEFAULT_PRIORITY: i32 = 50;

    #[derive(Clone, Default)]
    pub(crate) struct ModLoaderPriorities
    {
        pub(crate) default: i32,
        pub(crate) by_folder: BTreeMap<String, i32>,
    }

    impl ModLoaderPriorities
    {
        pub(crate) fn for_folder(&self, folder: &str) -> i32
        {
            return self
                .by_folder
                .get(&folder.to_ascii_lowercase())
                .copied()
                .unwrap_or(self.default);
        }
    }

    pub(crate) fn parse_modloader_priorities(_text: &str) -> ModLoaderPriorities
    {
        return ModLoaderPriorities {
            default: MODLOADER_BUILTIN_DEFAULT_PRIORITY,
            by_folder: BTreeMap::new(),
        };
    }

    pub(crate) fn parse_modloader_priorities_for(
        _text: &str,
        _profile: &str,
    ) -> ModLoaderPriorities
    {
        return parse_modloader_priorities("");
    }
}

#[cfg(not(feature = "modloader-ini"))]
pub(crate) use self::unavailable::{
    MODLOADER_BUILTIN_DEFAULT_PRIORITY, ModLoaderPriorities, parse_modloader_priorities,
    parse_modloader_priorities_for,
};

/// Read and parse `<game_root>/modloader/modloader.ini`, if present, as the
/// game applies it when launched normally: for the active ModLoader profile.
pub(crate) fn read_modloader_priorities(game_root: &Path) -> Option<ModLoaderPriorities>
{
    let text = read_modloader_ini(game_root)?;
    return Some(parse_modloader_priorities(&text));
}

/// The priorities a manager profile's runs see: those of its managed ModLoader
/// profile (`SAMM_<profile>`, activated with `-modprof`) once a run wrote one,
/// otherwise those of the active ModLoader profile.
pub(crate) fn read_modloader_priorities_for_profile(
    game_root: &Path,
    profile_name: &str,
) -> Option<ModLoaderPriorities>
{
    let text = read_modloader_ini(game_root)?;
    let managed = modloader_managed_profile_name(profile_name);
    let prefix = format!("profiles.{}.", managed.to_ascii_lowercase());
    let written = ini_sections(&text)
        .iter()
        .any(|section| section.name.to_ascii_lowercase().starts_with(&prefix));
    let profile = if written { managed } else { modloader_active_profile(&text) };
    return Some(parse_modloader_priorities_for(&text, &profile));
}
