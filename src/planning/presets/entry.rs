//! One setting line of a key/value config file: the parser that finds them and the identities that compare them across files.

use crate::prelude::section_header_name;
use serde::Serialize;

/// One setting line in a key/value configuration file (`ReShade.ini`, a
/// ReShade preset, `enbseries.ini`, `enblocal.ini`, or any similar config).
#[derive(Clone, Debug, Serialize)]
pub(crate) struct PresetEntry
{
    /// The `[Section]` the line sits in, when the file uses sections.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) section: Option<String>,
    pub(crate) key: String,
    pub(crate) value: String,
    /// 1-based line number in the source file.
    pub(crate) line: usize,
}

/// Parse a key/value configuration document. Comments (`;`, `#`, `//`) and
/// lines without `=` are ignored; `[Section]` headers scope the lines after
/// them. The first `=` separates key and value, so values may contain `=`.
pub(crate) fn parse_preset(text: &str) -> Vec<PresetEntry>
{
    let mut entries = Vec::new();
    let mut section: Option<String> = None;
    for (index, raw) in text.lines().enumerate()
    {
        let line = raw.trim();
        if line.is_empty()
        {
            continue;
        }
        if let Some(name) = section_header_name(line)
        {
            section = Some(name.to_string());
            continue;
        }
        if is_comment_line(line)
        {
            continue;
        }
        let Some((key, value)) = split_setting(line) else {
            continue;
        };
        entries.push(PresetEntry {
            section: section.clone(),
            key: key.to_string(),
            value: value.to_string(),
            line: index.saturating_add(1),
        });
    }
    return entries;
}

pub(super) fn is_comment_line(line: &str) -> bool
{
    return line.starts_with(';') || line.starts_with('#') || line.starts_with("//");
}

pub(super) fn split_setting(line: &str) -> Option<(&str, &str)>
{
    if let Some((key, value)) = line.split_once('=')
    {
        let key = key.trim();
        if key.is_empty()
        {
            return None;
        }
        // Keys may contain spaces: ENB shader parameter files spell settings as
        // `Bloom - Size=0.25` or `CC: Gamma=0.85`, and those are real settings.
        return Some((key, value.trim()));
    }
    // Tab-separated key/value files (`visualSettings.dat`) align the value with
    // a tab. The key must be one token; prose lines are not settings.
    let (key, value) = line.split_once('\t')?;
    let key = key.trim();
    if key.is_empty() || key.contains(char::is_whitespace)
    {
        return None;
    }
    return Some((key, value.trim()));
}

/// Identity of a setting: section plus key.
pub(super) fn entry_id(entry: &PresetEntry) -> String
{
    return match &entry.section
    {
        Some(section) => format!("{section}/{}", entry.key),
        None => entry.key.clone(),
    };
}

/// Case-insensitive identity used to compare a setting across config files:
/// INI sections and keys are conventionally case-insensitive, so
/// `DefaultCameraAngleInTLAD` and `DefaultCameraAngleInTLaD` are one setting.
pub(super) fn entry_match_key(entry: &PresetEntry) -> String
{
    return match &entry.section
    {
        Some(section) => format!(
            "{}/{}",
            section.to_ascii_lowercase(),
            entry.key.to_ascii_lowercase()
        ),
        None => entry.key.to_ascii_lowercase(),
    };
}
