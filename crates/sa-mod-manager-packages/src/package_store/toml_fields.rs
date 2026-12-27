//! Reading typed fields out of a TOML table, with errors a package author can act on.

use crate::prelude::*;

pub(super) fn optional_bool_flag(table: &toml::Table, key: &str) -> Result<bool, String>
{
    let Some(value) = table.get(key) else
    {
        return Ok(false);
    };
    let Some(flag) = value.as_bool() else
    {
        return Err(format!("field `{key}` must be a boolean"));
    };
    return Ok(flag);
}

pub(super) fn parse_relative_folders(
    table: &toml::Table,
    key: &str,
    path: &Path,
) -> Result<Vec<String>, String>
{
    let mut folders = Vec::new();
    for folder in optional_string_list(table, key)?
    {
        let trimmed = folder.trim_matches('/');
        if trimmed.is_empty()
            || trimmed.split('/').any(|part| part.is_empty() || part == ".." || part == ".")
        {
            return Err(format!(
                "{} field `{key}` folder `{folder}` must be a relative folder",
                path.display()
            ));
        }
        folders.push(trimmed.to_string());
    }
    Ok(folders)
}

pub fn validate_folder_name(kind: &str, name: &str) -> Result<(), String>
{
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.contains(':')
    {
        return Err(format!("{kind} `{name}` must be one folder name"));
    }
    return Ok(());
}

/// A placement destination is a relative folder under the game root: it may be
/// empty or `.` for the root itself, but never absolute or containing `..`.
pub fn validate_relative_destination(kind: &str, destination: &str) -> Result<(), String>
{
    let normalized = destination.replace('\\', "/");
    if normalized.starts_with('/') || normalized.contains(':')
    {
        return Err(format!(
            "destination `{destination}` for `{kind}` must be relative to the game root"
        ));
    }
    for segment in normalized.split('/')
    {
        if segment == ".."
        {
            return Err(format!(
                "destination `{destination}` for `{kind}` must stay inside the game root"
            ));
        }
    }
    return Ok(());
}

pub(super) fn parse_string_pairs(table: &toml::Table, key: &str) -> Result<Vec<(String, String)>, String>
{
    let Some(value) = table.get(key) else
    {
        return Ok(Vec::new());
    };
    let Some(items) = value.as_array() else
    {
        return Err(format!("field `{key}` must be an array of string pairs"));
    };
    let mut pairs = Vec::with_capacity(items.len());
    for item in items
    {
        let Some(pair) = item.as_array() else
        {
            return Err(format!("field `{key}` must be an array of string pairs"));
        };
        let [first, second] = pair.as_slice() else
        {
            return Err(format!("field `{key}` entries must have exactly two strings"));
        };
        let (Some(first), Some(second)) = (first.as_str(), second.as_str()) else
        {
            return Err(format!("field `{key}` entries must be strings"));
        };
        pairs.push((first.to_string(), second.to_string()));
    }
    return Ok(pairs);
}

pub(super) fn parse_folder_list(table: &toml::Table, key: &str) -> Result<Vec<Vec<String>>, String>
{
    let Some(items) = table.get(key).and_then(toml::Value::as_array) else
    {
        return Err(format!("field `{key}` must be an array of folder paths"));
    };
    let mut folders = Vec::with_capacity(items.len());
    for item in items
    {
        folders.push(parse_folder_segments(key, Some(item))?);
    }
    return Ok(folders);
}

pub(super) fn parse_folder_segments(key: &str, value: Option<&toml::Value>) -> Result<Vec<String>, String>
{
    let Some(items) = value.and_then(toml::Value::as_array) else
    {
        return Err(format!("field `{key}` must be an array of folder names"));
    };
    if items.is_empty()
    {
        return Err(format!("field `{key}` must name at least one folder"));
    }
    let mut segments = Vec::with_capacity(items.len());
    for item in items
    {
        let Some(segment) = item.as_str() else
        {
            return Err(format!("field `{key}` must be an array of folder names"));
        };
        if segment.is_empty()
            || segment == "."
            || segment == ".."
            || segment.contains('/')
            || segment.contains('\\')
            || segment.contains(':')
        {
            return Err(format!("folder name `{segment}` in `{key}` must be one path segment"));
        }
        segments.push(segment.to_string());
    }
    return Ok(segments);
}

pub(super) fn parse_toml_table(path: &Path) -> Result<toml::Table, String>
{
    let text = fs::read_to_string(path).map_err(|err| format!("read {}: {err}", path.display()))?;
    let parsed: toml::Value = toml::from_str(&text)
        .map_err(|err| format!("invalid {}: {err}", path.display()))?;
    let toml::Value::Table(mut root) = parsed else
    {
        return Err(format!("{} is not a TOML table", path.display()));
    };
    crate::published_names::update_package_file(path, &mut root);
    return Ok(root);
}

/// A discovery name is one relative path segment: no separators and no `.`/`..`.
pub(super) fn validate_discovery_name(kind: &str, name: &str) -> Result<(), String>
{
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.contains(':')
    {
        return Err(format!("discovery {kind} `{name}` must be one file or folder name"));
    }
    return Ok(());
}

pub(super) fn required_text<'a>(table: &'a toml::Table, key: &str) -> Result<&'a str, String>
{
    let Some(text) = table.get(key).and_then(toml::Value::as_str) else
    {
        return Err(format!("field `{key}` must be a string"));
    };
    if text.is_empty()
    {
        return Err(format!("field `{key}` is empty"));
    }
    return Ok(text);
}

pub(super) fn string_list(table: &toml::Table, key: &str) -> Result<Vec<String>, String>
{
    let Some(value) = table.get(key) else
    {
        return Err(format!("missing field `{key}`"));
    };
    let Some(items) = value.as_array() else
    {
        return Err(format!("field `{key}` must be an array of strings"));
    };
    let mut values = Vec::with_capacity(items.len());
    for item in items
    {
        let Some(text) = item.as_str() else
        {
            return Err(format!("field `{key}` must be an array of strings"));
        };
        values.push(text.to_string());
    }
    return Ok(values);
}

pub(super) fn optional_string_list(table: &toml::Table, key: &str) -> Result<Vec<String>, String>
{
    if !table.contains_key(key)
    {
        return Ok(Vec::new());
    }
    return string_list(table, key);
}

/// A field that may be left out, but not left empty.
pub(super) fn optional_text(table: &toml::Table, key: &str) -> Result<Option<String>, String>
{
    let Some(value) = table.get(key) else
    {
        return Ok(None);
    };
    let Some(text) = value.as_str() else
    {
        return Err(format!("field `{key}` must be a string"));
    };
    let text = text.trim();
    if text.is_empty() || text.chars().any(char::is_control)
    {
        return Err(format!("field `{key}` must be a single line and not empty"));
    }
    return Ok(Some(text.to_string()));
}
