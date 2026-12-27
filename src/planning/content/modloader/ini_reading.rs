//! Reading the loader's config through the plugin that answers `modloader_ini`.

use super::{LoaderRules, Path, read_text_any_encoding_capped, MAX_CONTROL_FILE_BYTES};

#[derive(Clone, Debug, Default, serde::Deserialize)]
pub(crate) struct IniSection
{
    pub(crate) name: String,
    pub(crate) entries: Vec<(String, String)>,
}

impl LoaderRules
{
    pub(crate) fn ini_sections(&self, text: &str) -> Vec<IniSection>
    {
        return self
            .ask("ini_sections", serde_json::json!({ "text": text }))
            .and_then(|response| return serde_json::from_value(response.get("sections")?.clone()).ok())
            .unwrap_or_default();
    }
}

/// The loader's config, decoded whatever its encoding. A loader may write it in
/// the system code page, where a Cyrillic folder name is not UTF-8; read only
/// as UTF-8, such a file read as empty.
pub(crate) fn read_modloader_ini(game_root: &Path) -> Option<String>
{
    let path = crate::workspace::modloader_layout(game_root)?.config_file?;
    return read_text_any_encoding_capped(&path, MAX_CONTROL_FILE_BYTES)
        .ok()
        .map(|(text, _encoding)| text);
}
