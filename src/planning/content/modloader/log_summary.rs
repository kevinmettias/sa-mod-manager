//! ModLoader log reader and compatibility re-exports for the extracted parser.

use super::{Path, read_text_any_encoding_capped};
pub(crate) use sa_mod_manager_modloader_ini::{
    MAX_MODLOADER_LOG_BYTES, ModLoaderLogSummary, parse_modloader_log,
};

/// Read and summarize `<game_root>/modloader/modloader.log`, if present.
pub(crate) fn read_modloader_log(game_root: &Path) -> Option<ModLoaderLogSummary>
{
    let path = crate::workspace::modloader_layout(game_root)?.log?;
    // ModLoader writes the log in the system code page, with each mod folder's
    // name in it; read only as UTF-8, one Cyrillic name hid every error.
    let (text, _encoding) = read_text_any_encoding_capped(&path, MAX_MODLOADER_LOG_BYTES).ok()?;
    return Some(parse_modloader_log(&text));
}
