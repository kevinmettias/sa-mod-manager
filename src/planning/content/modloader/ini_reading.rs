//! Reading modloader.ini plus compatibility re-exports for the extracted ini parser.

use super::{Path, read_text_any_encoding_capped, MAX_CONTROL_FILE_BYTES};
#[cfg(feature = "modloader-ini")]
pub(crate) use sa_mod_manager_modloader_ini::{
    IniLookup, IniSection, ini_sections, ini_value_in_section,
};

#[cfg(not(feature = "modloader-ini"))]
mod unavailable
{
    pub(crate) struct IniSection
    {
        pub(crate) name: String,
        pub(crate) entries: Vec<(String, String)>,
    }

    pub(crate) struct IniLookup<'a>
    {
        pub(crate) ini: &'a str,
        pub(crate) section: &'a str,
        pub(crate) key: &'a str,
    }

    pub(crate) fn ini_sections(_text: &str) -> Vec<IniSection>
    {
        return Vec::new();
    }

    pub(crate) fn ini_value_in_section(_lookup: IniLookup<'_>) -> Option<String>
    {
        return None;
    }
}

#[cfg(not(feature = "modloader-ini"))]
pub(crate) use self::unavailable::{
    IniLookup, IniSection, ini_sections, ini_value_in_section,
};

/// The game's `modloader.ini`, decoded whatever its encoding. ModLoader writes
/// it in the system code page, where a Cyrillic folder name is not UTF-8; read
/// only as UTF-8, such a file read as empty.
pub(crate) fn read_modloader_ini(game_root: &Path) -> Option<String>
{
    let path = crate::workspace::modloader_layout(game_root)?.config_file?;
    return read_text_any_encoding_capped(&path, MAX_CONTROL_FILE_BYTES)
        .ok()
        .map(|(text, _encoding)| text);
}
