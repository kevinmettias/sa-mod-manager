//! Reading modloader.ini through the package-declared `modloader_ini` plugin
//! operation.

use super::{Path, read_text_any_encoding_capped, MAX_CONTROL_FILE_BYTES};

#[derive(Clone, Debug, Default, serde::Deserialize)]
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

pub(crate) fn ini_sections(text: &str) -> Vec<IniSection>
{
    let mut payload = serde_json::json!({ "text": text });
    if let Some(response) = super::invoke_modloader_ini("ini_sections", &mut payload)
        && let Some(sections) = response.get("sections")
        && let Ok(parsed) = serde_json::from_value::<Vec<IniSection>>(sections.clone())
    {
        return parsed;
    }
    return Vec::new();
}

pub(crate) fn ini_value_in_section(lookup: IniLookup<'_>) -> Option<String>
{
    let mut payload = serde_json::json!({
        "text": lookup.ini,
        "section": lookup.section,
        "key": lookup.key,
    });
    let response = super::invoke_modloader_ini("ini_value", &mut payload)?;
    return response
        .get("value")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
}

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
