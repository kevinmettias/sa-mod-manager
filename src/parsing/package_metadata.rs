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

/// A deliberately small TOML reader for Forge/NeoForge `mods.toml`: it reads
/// `[[mods]]`, `[[dependencies.<owner>]]` and their scalar keys. Anything more
/// exotic is ignored rather than guessed at.
fn parse_forge_metadata(text: &str, source: &str, format: &str) -> Option<PackageMetadata>
{
    #[derive(PartialEq)]
    enum Section
    {
        None,
        Mods,
        Dependencies,
    }

    let mut section = Section::None;
    let mut id = None;
    let mut name = None;
    let mut version = None;
    let mut description = None;
    let mut authors = None;
    let mut logo = None;
    let mut current_dependency: Option<BTreeMap<String, String>> = None;
    let mut dependencies_raw: Vec<BTreeMap<String, String>> = Vec::new();
    for raw in text.lines()
    {
        let line = raw.split('#').next().unwrap_or_default().trim();
        if line.is_empty()
        {
            continue;
        }
        if line.starts_with("[[")
        {
            if let Some(dependency) = current_dependency.take()
            {
                dependencies_raw.push(dependency);
            }
            if line.starts_with("[[mods]]")
            {
                section = Section::Mods;
            }
            else if line.starts_with("[[dependencies.")
            {
                section = Section::Dependencies;
                current_dependency = Some(BTreeMap::new());
            }
            else
            {
                section = Section::None;
            }
            continue;
        }
        if line.starts_with('[')
        {
            if let Some(dependency) = current_dependency.take()
            {
                dependencies_raw.push(dependency);
            }
            section = Section::None;
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = unquote_toml(value.trim());
        match section
        {
            Section::Mods => match key
            {
                "modId" if id.is_none() => id = Some(value),
                "displayName" if name.is_none() => name = Some(value),
                "version" if version.is_none() => version = Some(value),
                "description" if description.is_none() => description = Some(value),
                "authors" if authors.is_none() => authors = toml_list_text(&value),
                "logoFile" if logo.is_none() => logo = Some(value),
                _ => {}
            },
            Section::Dependencies => {
                if let Some(dependency) = current_dependency.as_mut()
                {
                    dependency.insert(key.to_string(), value);
                }
            }
            Section::None => {}
        }
    }
    if let Some(dependency) = current_dependency.take()
    {
        dependencies_raw.push(dependency);
    }
    let mut dependencies = Vec::new();
    for dependency in dependencies_raw
    {
        let Some(dependency_id) = dependency.get("modId").cloned() else {
            continue;
        };
        // NeoForge names the role with `type` (required, optional,
        // incompatible, discouraged) where Forge uses `mandatory`.
        let role = dependency.get("type").map(|value| value.to_ascii_lowercase());
        let mandatory = match role.as_deref()
        {
            Some("optional" | "discouraged") => false,
            Some(_) => true,
            None => dependency
                .get("mandatory")
                .map(|value| value.eq_ignore_ascii_case("true"))
                .unwrap_or(true),
        };
        let ordering = dependency
            .get("ordering")
            .map(|value| value.to_ascii_uppercase())
            .unwrap_or_default();
        let kind = if role.as_deref() == Some("incompatible")
        {
            "conflicts"
        }
        else if role.as_deref() == Some("discouraged")
        {
            // A warning in NeoForge, never a hard conflict; recorded, but no
            // evaluator kind acts on it.
            "discourages"
        }
        else if !mandatory
        {
            "suggests"
        }
        else if ordering == "BEFORE"
        {
            "before"
        }
        else if ordering == "AFTER"
        {
            "after"
        }
        else
        {
            "requires"
        };
        dependencies.push(DeclaredDependency {
            id: dependency_id,
            version: dependency.get("versionRange").cloned(),
            kind: kind.to_string(),
            mandatory,
        });
    }
    if id.is_none() && dependencies.is_empty()
    {
        return None;
    }
    return Some(PackageMetadata {
        source: source.to_string(),
        format: format.to_string(),
        id,
        name,
        version,
        description,
        author: authors,
        dependencies,
        screenshot: logo,
    });
}

fn toml_list_text(value: &str) -> Option<String>
{
    let trimmed = value.trim();
    if !(trimmed.starts_with('[') && trimmed.ends_with(']'))
    {
        let single = unquote_toml(trimmed);
        return if single.trim().is_empty() { None } else { Some(single) };
    }
    let inner = &trimmed[1..trimmed.len().saturating_sub(1)];
    let items: Vec<String> = inner
        .split(',')
        .map(unquote_toml)
        .map(|item| item.trim().to_string())
        .filter(|item| !item.is_empty())
        .collect();
    return if items.is_empty() {
        None
    } else {
        Some(items.join(", "))
    };
}

fn unquote_toml(value: &str) -> String
{
    let trimmed = value.trim();
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if trimmed.len() >= QUOTE_PAIR_BYTES
        && ((trimmed.starts_with('"') && trimmed.ends_with('"'))
            || (trimmed.starts_with('\'') && trimmed.ends_with('\'')))
    {
        return trimmed[1..trimmed.len() - 1].to_string();
    }
    return trimmed.to_string();
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the plugin under judgment is what these name.
    const SAMPLE_HEIGHT: f32 = 1.7;
    const SAMPLE_HEDR_PADDING_BYTES: usize = 8;
    const SAMPLE_HEADER_PADDING_BYTES: usize = 12;

    #[test]
    fn platform_dependencies_follow_the_metadata_ecosystem()
    {
        let fabric = ecosystem_platform_dependencies("fabric");
        assert!(fabric.contains(&"fabricloader"));
        assert!(!fabric.contains(&"forge"));
        let forge = ecosystem_platform_dependencies("forge");
        assert!(forge.contains(&"forge"));
        assert!(!forge.contains(&"fabricloader"));
        let neoforge = ecosystem_platform_dependencies("neoforge");
        assert!(neoforge.contains(&"neoforge"));
        assert!(!neoforge.contains(&"forge"));
        assert!(ecosystem_platform_dependencies("bethesda").is_empty());
        assert!(ecosystem_platform_dependencies("unknown").is_empty());
    }

    #[test]
    fn fluffy_modinfo_names_the_mod()
    {
        let text = "; comment\nname: Sherry with pink clothes\ndescription: Turns Sherry pink: really.\nauthor: Someone\nversion: v1.0\n";
        let parsed = parse_fluffy_modinfo(text, "Mod/modinfo.ini").fixture("modinfo parses");
        assert_eq!(parsed.format, "fluffy-modinfo");
        assert_eq!(parsed.name.as_deref(), Some("Sherry with pink clothes"));
        assert_eq!(parsed.version.as_deref(), Some("v1.0"));
        assert!(
            parse_fluffy_modinfo("screenshot: x.png\n", "Mod/modinfo.ini").is_none(),
            "a screenshot alone names nothing"
        );
        // Real packages use `key=value` (the sample mod shipped with Fluffy).
        let equals = parse_fluffy_modinfo(
            "name=Style Switch Text Effects - Short\nscreenshot=SS.png\nauthor=Nxus64\n",
            "Mod/modinfo.ini",
        )
        .fixture("key=value modinfo parses");
        assert_eq!(
            equals.name.as_deref(),
            Some("Style Switch Text Effects - Short")
        );
    }

    #[test]
    fn bethesda_plugin_masters_become_ordering_declarations()
    {
        let bytes = bethesda_plugin(&["Skyrim.esm", "Update.esm"]);
        let metadata = parse_bethesda_plugin(&bytes, "Mods/Example.esp").fixture("parse plugin");
        assert_eq!(metadata.format, "bethesda");
        assert_eq!(metadata.id.as_deref(), Some("Example"));
        assert_eq!(metadata.version.as_deref(), Some("1.7")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        let ids: Vec<&str> = metadata
            .dependencies
            .iter()
            .map(|dependency| dependency.id.as_str())
            .collect();
        assert_eq!(ids, vec!["Skyrim.esm", "Update.esm"]);
        assert!(metadata
            .dependencies
            .iter()
            .all(|dependency| dependency.kind == "after" && dependency.mandatory));
    }

    fn bethesda_plugin(masters: &[&str]) -> Vec<u8>
    {
        let mut data = Vec::new();
        let mut hedr = SAMPLE_HEIGHT.to_le_bytes().to_vec();
        hedr.extend_from_slice(&[0u8; SAMPLE_HEDR_PADDING_BYTES]);
        let subrecord_value_2 = subrecord_bytes(b"HEDR", &hedr);
        data.extend(subrecord_value_2);
        for master in masters
        {
            let mut name = master.as_bytes().to_vec();
            name.push(0);
            let subrecord_value = subrecord_bytes(b"MAST", &name);
            data.extend(subrecord_value);
        }
        let mut header = b"TES4".to_vec();
        header.extend_from_slice(&(data.len() as u32).to_le_bytes());
        header.extend_from_slice(&0u32.to_le_bytes());
        header.extend_from_slice(&[0u8; SAMPLE_HEADER_PADDING_BYTES]);
        header.extend_from_slice(&data);
        return header;
    }

    fn subrecord_bytes(kind: &[u8; U32_BYTES], data: &[u8]) -> Vec<u8>
    {
        let mut bytes = kind.to_vec();
        bytes.extend_from_slice(&(data.len() as u16).to_le_bytes());
        bytes.extend_from_slice(data);
        return bytes;
    }

    #[test]
    fn resource_pack_metadata_records_format_and_description()
    {
        let metadata = parse_resource_pack_metadata(
            r#"{"pack":{"pack_format":34,"description":"Better Textures"}}"#,
            "pack.mcmeta",
        )
        .fixture("parse pack");
        assert_eq!(metadata.format, "minecraft-pack");
        assert_eq!(metadata.version.as_deref(), Some("34"));
        assert_eq!(metadata.name.as_deref(), Some("Better Textures"));
        assert!(metadata.dependencies.is_empty());
    }

    #[test]
    fn fabric_manifests_supply_ids_and_dependencies()
    {
        let text = r#"{
            "id": "examplemod",
            "name": "Example Mod",
            "version": "2.0.1",
            "depends": {"fabricloader": ">=0.14", "fabric-api": "*"},
            "breaks": {"badmod": "<1.0"},
            "suggests": {"jei": "*"}
        }"#;
        let metadata = parse_fabric_metadata(text, "fabric.mod.json").fixture("parse");
        assert_eq!(metadata.id.as_deref(), Some("examplemod"));
        assert_eq!(metadata.version.as_deref(), Some("2.0.1")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert!(metadata.dependencies.iter().any(|dependency| {
            dependency.id == "fabric-api"
                && dependency.kind == "requires"
                && dependency.mandatory
        }));
        assert!(metadata.dependencies.iter().any(|dependency| {
            dependency.id == "badmod" && dependency.kind == "conflicts"
        }));
        assert!(metadata.dependencies.iter().any(|dependency| {
            dependency.id == "jei" && dependency.kind == "suggests" && !dependency.mandatory
        }));
    }

    #[test]
    fn forge_manifests_supply_ordering_and_mandatory_flags()
    {
        let text = r#"
modLoader="javafml"
loaderVersion="[40,)"
license="MIT"

[[mods]]
modId="examplemod"
version="1.4.0"
displayName="Example Forge Mod"

[[dependencies.examplemod]]
modId="forge"
mandatory=true
versionRange="[40,)"
ordering="NONE"

[[dependencies.examplemod]]
modId="othermod"
mandatory=true
versionRange="[1.0,)"
ordering="AFTER"

[[dependencies.examplemod]]
modId="optionalmod"
mandatory=false
versionRange="*"
"#;
        let metadata = parse_forge_metadata(text, "META-INF/mods.toml", "forge").fixture("parse");
        assert_eq!(metadata.id.as_deref(), Some("examplemod"));
        assert_eq!(metadata.name.as_deref(), Some("Example Forge Mod"));
        assert_eq!(metadata.version.as_deref(), Some("1.4.0")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert!(metadata
            .dependencies
            .iter()
            .any(|dependency| dependency.id == "othermod" && dependency.kind == "after"));
        assert!(metadata.dependencies.iter().any(|dependency| {
            dependency.id == "optionalmod" && dependency.kind == "suggests"
        }));
        assert!(metadata.dependencies.iter().any(|dependency| {
            dependency.id == "forge" && dependency.kind == "requires"
        }));
    }

    #[test]
    fn neoforge_dependency_types_keep_their_meaning()
    {
        // NeoForge's mods.toml names each dependency's role with `type`
        // instead of Forge's `mandatory`. Only `mandatory` was read, and it
        // defaults to true, so an optional integration became a required
        // dependency (a preflight blocker when absent) and an incompatible
        // mod read as one the package needs.
        let text = r#"
[[mods]]
modId="examplemod"
version="1.0.0"

[[dependencies.examplemod]]
modId="neoforge"
type="required"
versionRange="[20.4,)"
ordering="NONE"

[[dependencies.examplemod]]
modId="jei"
type="optional"
versionRange="*"

[[dependencies.examplemod]]
modId="rivalmod"
type="incompatible"
versionRange="*"

[[dependencies.examplemod]]
modId="oldmod"
type="discouraged"
versionRange="*"
"#;
        let metadata = parse_forge_metadata(text, "META-INF/neoforge.mods.toml", "neoforge").fixture("parse");
        let kind = |id: &str| {
            let dependency = metadata
                .dependencies
                .iter()
                .find(|dependency| dependency.id == id)
                .fixture("dependency");
            return (dependency.kind.clone(), dependency.mandatory);
        };
        assert_eq!(kind("neoforge"), ("requires".to_string(), true));
        assert_eq!(kind("jei"), ("suggests".to_string(), false));
        assert_eq!(kind("rivalmod"), ("conflicts".to_string(), true));
        assert_eq!(kind("oldmod"), ("discourages".to_string(), false));
    }
}
