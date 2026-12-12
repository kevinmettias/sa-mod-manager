use crate::prelude::*;

/// A TES4 plugin opens with its magic, data size and flags before records.
const U32_BYTES: usize = 4;
const TES4_MAGIC_BYTES: usize = 4;
const TES4_HEADER_BYTES: usize = 24;
const TES4_DATA_SIZE_AT: usize = 4;
const TES4_FLAGS_AT: usize = 8;
const TES4_COMPRESSED_FLAG: u32 = 0x0004_0000;
const TES4_RECORD_HEADER_BYTES: usize = 6;
const TES4_FIELD_SIZE_AT: usize = 4;
/// A quoted TOML value is wrapped in a matching pair of quotes.
const QUOTE_PAIR_BYTES: usize = 2;

const MAX_METADATA_BYTES: usize = 256 * 1024;
const MAX_PLUGIN_HEADER_BYTES: usize = 1024 * 1024;
const MAX_BETHESDA_PLUGINS: usize = 32;
const MAX_FLUFFY_MODINFO: usize = 4;

/// Loader and runtime ids the declaring ecosystem's launcher supplies, so a
/// package's `requires` on one needs no provider of its own. The mapping
/// belongs to the metadata format, not to the dependency evaluator: a Forge
/// plugin requiring `fabricloader` declares a real missing dependency, while a
/// Fabric mod requiring it does not.
pub(crate) fn ecosystem_platform_dependencies(format: &str) -> &'static [&'static str]
{
    return match format
    {
        "fabric" => &["minecraft", "java", "fabricloader"],
        "forge" => &["minecraft", "java", "forge"],
        "neoforge" => &["minecraft", "java", "neoforge"],
        _ => &[],
    };
}

/// Whether a declaration needs another mod to be present, not just placed in
/// order. `requires` always does. Forge and NeoForge fold a mandatory
/// dependency's `ordering` into its kind, so their mandatory `after`/`before`
/// still require the other mod. A Bethesda master is required as well, but the
/// game's own masters are no mod the manager could provide, so masters stay
/// ordering declarations.
pub(crate) fn has_requirement_declaration(format: &str, dependency: &DeclaredDependency) -> bool
{
    if dependency.kind.eq_ignore_ascii_case("requires")
    {
        return true;
    }
    let ordered = dependency.kind.eq_ignore_ascii_case("after")
        || dependency.kind.eq_ignore_ascii_case("before");
    return ordered && dependency.mandatory && matches!(format, "forge" | "neoforge");
}

pub(crate) fn collect_package_metadata(
    package: &Path,
    entries: &[PackageEntry],
) -> Vec<PackageMetadata>
{
    let mut metadata = Vec::new();
    for entry in entries.iter().filter(|entry| !entry.is_dir)
    {
        let lower = entry.path.to_ascii_lowercase();
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if lower.ends_with(".esp") || lower.ends_with(".esm") || lower.ends_with(".esl")
        {
            if metadata
                .iter()
                .filter(|parsed: &&PackageMetadata| parsed.format == "bethesda")
                .count()
                >= MAX_BETHESDA_PLUGINS
            {
                continue;
            }
            if let Some(parsed) = bethesda_plugin_metadata(package, &entry.path)
            {
                metadata.push(parsed);
            }
            continue;
        }
        if lower.ends_with("pack.mcmeta")
        {
            if let Ok(Some(text)) =
                read_package_text_file(package, &entry.path, MAX_METADATA_BYTES)
                && let Some(parsed) = parse_resource_pack_metadata(&text, &entry.path)
            {
                metadata.push(parsed);
            }
            continue;
        }
        // Fluffy Manager 5000 (Capcom games: DMC5, Resident Evil, …) writes a
        // `modinfo.ini` beside the mod with display metadata.
        if lower.ends_with("modinfo.ini")
        {
            if metadata
                .iter()
                .filter(|parsed: &&PackageMetadata| parsed.format == "fluffy-modinfo")
                .count()
                >= MAX_FLUFFY_MODINFO
            {
                continue;
            }
            if let Ok(Some(text)) = read_package_text_file(package, &entry.path, MAX_METADATA_BYTES)
                && let Some(parsed) = parse_fluffy_modinfo(&text, &entry.path)
            {
                metadata.push(parsed);
            }
            continue;
        }
        let format = if lower.ends_with("fabric.mod.json")
        {
            "fabric"
        }
        else if lower.ends_with("neoforge.mods.toml")
        {
            "neoforge"
        }
        else if lower.ends_with("meta-inf/mods.toml")
        {
            "forge"
        }
        else
        {
            continue;
        };
        let text = match read_package_text_file(package, &entry.path, MAX_METADATA_BYTES)
        {
            Ok(Some(text)) => text,
            Ok(None) => continue,
            Err(err) => {
                log_warn!("could not read package metadata {}: {err}", entry.path);
                continue;
            }
        };
        let parsed = if format == "fabric"
        {
            parse_fabric_metadata(&text, &entry.path)
        }
        else
        {
            parse_forge_metadata(&text, &entry.path, format)
        };
        match parsed
        {
            Some(parsed) => metadata.push(parsed),
            None => log_warn!("package metadata is invalid: {}", entry.path),
        }
    }
    return metadata;
}

/// Presentation metadata parsed from one Bethesda plugin file.
fn bethesda_plugin_metadata(package: &Path, path: &str) -> Option<PackageMetadata>
{
    return match read_package_bytes_file(package, path, MAX_PLUGIN_HEADER_BYTES)
    {
        Ok(Some(bytes)) => parse_bethesda_plugin(&bytes, path),
        Ok(None) => None,
        Err(err) =>
        {
            log_warn!("could not read plugin {path}: {err}");
            None
        }
    };
}

/// Bethesda plugin headers declare their master files. A master must load
/// before the plugin that needs it, so each master becomes an `after`
/// declaration (this plugin loads after that file).
fn parse_bethesda_plugin(bytes: &[u8], source: &str) -> Option<PackageMetadata>
{
    if bytes.len() < TES4_HEADER_BYTES || &bytes[0..TES4_MAGIC_BYTES] != b"TES4"
    {
        return None;
    }
    let data_size = u32::from_le_bytes(bytes[TES4_DATA_SIZE_AT..TES4_FLAGS_AT].try_into().ok()?) as usize;
    let flags = u32::from_le_bytes(bytes[TES4_FLAGS_AT..TES4_FLAGS_AT + U32_BYTES].try_into().ok()?);
    // Compressed header data (rare) is not decoded here; report nothing rather
    // than guessing at the master list.
    if flags & TES4_COMPRESSED_FLAG != 0
    {
        return None;
    }
    let mut offset = TES4_HEADER_BYTES;
    let end = TES4_HEADER_BYTES
        .saturating_add(data_size)
        .min(bytes.len());
    let mut masters = Vec::new();
    let mut version = None;
    while offset + TES4_RECORD_HEADER_BYTES <= end
    {
        let kind = &bytes[offset..offset + U32_BYTES];
        let size = u16::from_le_bytes(
            bytes[offset + TES4_FIELD_SIZE_AT..offset + TES4_RECORD_HEADER_BYTES]
                .try_into()
                .ok()?,
        ) as usize;
        let start = offset + TES4_RECORD_HEADER_BYTES;
        let Some(data) = bytes.get(start..start.saturating_add(size)) else {
            break;
        };
        if kind == b"MAST"
        {
            let name = String::from_utf8_lossy(data)
                .trim_matches('\0')
                .trim()
                .to_string();
            if !name.is_empty()
            {
                masters.push(name);
            }
        }
        else if kind == b"HEDR" && data.len() >= U32_BYTES
        {
            let value = f32::from_le_bytes(data[..U32_BYTES].try_into().ok()?);
            version = Some(format!("{value}"));
        }
        offset = start.saturating_add(size);
    }
    let file_name = source.rsplit('/').next().unwrap_or(source);
    let id = file_name
        .rsplit_once('.')
        .map(|(stem, _)| stem.to_string())
        .unwrap_or_else(|| file_name.to_string());
    let dependencies = masters
        .into_iter()
        .map(|master| DeclaredDependency {
            id: master,
            version: None,
            kind: "after".to_string(),
            mandatory: true,
        })
        .collect::<Vec<_>>();
    if dependencies.is_empty() && version.is_none()
    {
        return None;
    }
    return Some(PackageMetadata {
        source: source.to_string(),
        format: "bethesda".to_string(),
        id: Some(id),
        name: Some(file_name.to_string()),
        version,
        description: None,
        author: None,
        dependencies,
        screenshot: None,
    });
}

/// A Minecraft resource/data pack declares only its pack format and a display
/// description; recording it identifies the ecosystem even though there are no
/// dependencies to resolve.
fn parse_resource_pack_metadata(text: &str, source: &str) -> Option<PackageMetadata>
{
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let pack = value.get("pack")?;
    let format = pack.get("pack_format").and_then(metadata_version_text);
    let description = pack.get("description").and_then(|description| {
        description
            .as_str()
            .map(str::to_string)
            .or_else(|| description.get("text").and_then(serde_json::Value::as_str).map(str::to_string))
    });
    return Some(PackageMetadata {
        source: source.to_string(),
        format: "minecraft-pack".to_string(),
        id: None,
        name: description.clone(),
        version: format,
        description,
        author: None,
        dependencies: Vec::new(),
        screenshot: None,
    });
}

/// Read dependency/ordering metadata from the package's own manifests. These
/// are the well-known formats modding ecosystems already publish; reading them
/// replaces readme guessing with declared facts, and the generic dependency and
/// load-order models can consume them whichever game the package belongs to.
/// Fluffy Manager's `modinfo.ini`: `key: value` lines (name, description,
/// author, version, screenshot). Only the fields the manager models are kept.
fn parse_fluffy_modinfo(text: &str, source: &str) -> Option<PackageMetadata>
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

fn is_metadata_comment_or_blank(line: &str) -> bool
{
    return line.is_empty() || line.starts_with(';') || line.starts_with('#');
}

/// Fluffy's readme documents `key: value`, but real packages in the wild use
/// `key=value`; accept whichever separator appears first.
fn split_modinfo_line(line: &str) -> Option<(&str, &str)>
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

fn parse_fabric_metadata(text: &str, source: &str) -> Option<PackageMetadata>
{
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let mut dependencies = Vec::new();
    for (field, kind, mandatory) in [
        ("depends", "requires", true),
        ("breaks", "conflicts", true),
        ("suggests", "suggests", false),
    ]
    {
        let Some(object) = value.get(field).and_then(serde_json::Value::as_object) else {
            continue;
        };
        for (id, version) in object
        {
            dependencies.push(DeclaredDependency {
                id: id.clone(),
                version: metadata_version_text(version),
                kind: kind.to_string(),
                mandatory,
            });
        }
    }
    let description = value.get("description").and_then(json_text_value);
    let author = json_authors(value.get("authors"));
    let icon = value
        .get("icon")
        .and_then(serde_json::Value::as_str)
        .filter(|icon| !icon.starts_with("data:"))
        .map(str::to_string);
    return Some(PackageMetadata {
        source: source.to_string(),
        format: "fabric".to_string(),
        id: value
            .get("id")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string),
        name: value
            .get("name")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string),
        version: value.get("version").and_then(metadata_version_text),
        description,
        author,
        dependencies,
        screenshot: icon,
    });
}

fn metadata_version_text(value: &serde_json::Value) -> Option<String>
{
    if let Some(text) = value.as_str()
    {
        return Some(text.to_string());
    }
    if let Some(number) = value.as_number()
    {
        return Some(number.to_string());
    }
    let array = value.as_array()?;
    let parts: Vec<String> = array.iter().filter_map(metadata_version_text).collect();
    return (!parts.is_empty()).then(|| parts.join(", "));
}

fn json_authors(value: Option<&serde_json::Value>) -> Option<String>
{
    let authors: Vec<String> = value
        .and_then(serde_json::Value::as_array)?
        .iter()
        .filter_map(|author| {
            author
                .as_str()
                .map(str::to_string)
                .or_else(|| author.get("name").and_then(serde_json::Value::as_str).map(str::to_string))
        })
        .filter(|author| !author.trim().is_empty())
        .collect();
    return if authors.is_empty() {
        None
    } else {
        Some(authors.join(", "))
    };
}

fn json_text_value(value: &serde_json::Value) -> Option<String>
{
    if let Some(text) = value.as_str()
    {
        return Some(text.to_string());
    }
    return value
        .get("text")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
}
