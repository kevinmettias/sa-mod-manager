//! Reading modloader.ini: the file from the game folder in whatever encoding it was written, its bracketed sections with their key = value lines, and single-key lookups.

use super::{Path, read_text_any_encoding_capped, MAX_CONTROL_FILE_BYTES};

/// The game's `modloader.ini`, decoded whatever its encoding. ModLoader writes
/// it in the system code page, where a Cyrillic folder name is not UTF-8; read
/// only as UTF-8, such a file read as empty.
pub(crate) fn read_modloader_ini(game_root: &Path) -> Option<String>
{
    let path = game_root.join("modloader").join("modloader.ini");
    return read_text_any_encoding_capped(&path, MAX_CONTROL_FILE_BYTES)
        .ok()
        .map(|(text, _encoding)| text);
}

/// One `[name]` section of an ini with its `key = value` lines, inline `;`
/// comments stripped.
pub(in crate::planning::content) struct IniSection
{
    pub(in crate::planning::content) name: String,
    pub(in crate::planning::content) entries: Vec<(String, String)>,
}

pub(in crate::planning::content) fn ini_sections(text: &str) -> Vec<IniSection>
{
    let mut sections: Vec<IniSection> = vec![IniSection {
        name: String::new(),
        entries: Vec::new(),
    }];
    for raw in text.lines()
    {
        let line = raw.split(';').next().unwrap_or("").trim();
        if let Some(name) = line.strip_prefix('[').and_then(|text| text.strip_suffix(']'))
        {
            sections.push(IniSection {
                name: name.trim().to_string(),
                entries: Vec::new(),
            });
            continue;
        }
        if let Some((key, value)) = line.split_once('=')
            && let Some(section) = sections.last_mut()
        {
            section
                .entries
                .push((key.trim().to_string(), value.trim().to_string()));
        }
    }
    return sections;
}

/// First `key = value` in the section whose header equals `section`
/// (case-insensitive), with inline `;` comments stripped.
pub(in crate::planning::content) struct IniLookup<'a>
{
    pub(in crate::planning::content) ini: &'a str,
    pub(in crate::planning::content) section: &'a str,
    pub(in crate::planning::content) key: &'a str,
}

pub(in crate::planning::content) fn ini_value_in_section(lookup: IniLookup<'_>) -> Option<String>
{
    let ini = lookup.ini;
    let section = lookup.section;
    let key = lookup.key;
    let mut in_section = false;
    for raw in ini.lines()
    {
        let line = raw.split(';').next().unwrap_or("").trim();
        if let Some(header) = line.strip_prefix('[').and_then(|section_text| section_text.strip_suffix(']'))
        {
            in_section = header.trim().eq_ignore_ascii_case(section);
            continue;
        }
        if !in_section
        {
            continue;
        }
        if let Some((found, value)) = line.split_once('=')
            && found.trim().eq_ignore_ascii_case(key)
        {
            return Some(value.trim().to_string());
        }
    }
    return None;
}
