//! Fluffy Manager 5000 `modinfo.ini` reader: `key: value` or `key=value` display metadata.

use super::PackageMetadata;

/// Read dependency/ordering metadata from the package's own manifests. These
/// are the well-known formats modding ecosystems already publish; reading them
/// replaces readme guessing with declared facts, and the generic dependency and
/// load-order models can consume them whichever game the package belongs to.
/// Fluffy Manager's `modinfo.ini`: `key: value` lines (name, description,
/// author, version, screenshot). Only the fields the manager models are kept.
pub(super) fn parse_fluffy_modinfo(text: &str, source: &str) -> Option<PackageMetadata>
{
    let mut name = None;
    let mut version = None;
    let mut description = None;
    let mut author = None;
    let mut screenshot = None;
    for raw in text.lines()
    {
        let line = raw.trim();
        if is_metadata_comment_or_blank(line)
        {
            continue;
        }
        let Some((key, value)) = split_modinfo_line(line) else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim();
        if value.is_empty()
        {
            continue;
        }
        match key.as_str()
        {
            "name" => name = Some(value.to_string()),
            "version" => version = Some(value.to_string()),
            "description" => description = Some(value.to_string()),
            "author" => author = Some(value.to_string()),
            "screenshot" => screenshot = Some(value.to_string()),
            _ => {}
        }
    }
    if name.is_none() && version.is_none()
    {
        return None;
    }
    return Some(PackageMetadata {
        source: source.to_string(),
        format: "fluffy-modinfo".to_string(),
        id: None,
        name,
        version,
        description,
        author,
        dependencies: Vec::new(),
        screenshot,
    });
}

pub(super) fn is_metadata_comment_or_blank(line: &str) -> bool
{
    return line.is_empty() || line.starts_with(';') || line.starts_with('#');
}

/// Fluffy's readme documents `key: value`, but real packages in the wild use
/// `key=value`; accept whichever separator appears first.
pub(super) fn split_modinfo_line(line: &str) -> Option<(&str, &str)>
{
    let separator = match (line.find(':'), line.find('='))
    {
        (Some(colon), Some(equals)) => colon.min(equals),
        (Some(colon), None) => colon,
        (None, Some(equals)) => equals,
        (None, None) => return None,
    };
    let key = line[..separator].trim();
    if key.is_empty() || key.contains(char::is_whitespace)
    {
        return None;
    }
    return Some((key, line[separator + 1..].trim()));
}
