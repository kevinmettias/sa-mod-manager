use crate::prelude::*;

const MAX_METADATA_BYTES: usize = 256 * 1024;
const MAX_PLUGIN_HEADER_BYTES: usize = 1024 * 1024;
const MAX_BETHESDA_PLUGINS: usize = 32;

/// Bethesda plugin headers declare their master files. A master must load
/// before the plugin that needs it, so each master becomes an `after`
/// declaration (this plugin loads after that file).
fn parse_bethesda_plugin(bytes: &[u8], source: &str) -> Option<PackageMetadata>
{
    if bytes.len() < 24 || &bytes[0..4] != b"TES4"
    {
        return None;
    }
    let data_size = u32::from_le_bytes(bytes[4..8].try_into().ok()?) as usize;
    let flags = u32::from_le_bytes(bytes[8..12].try_into().ok()?);
    // Compressed header data (rare) is not decoded here; report nothing rather
    // than guessing at the master list.
    if flags & 0x0004_0000 != 0
    {
        return None;
    }
    let mut offset = 24usize;
    let end = 24usize.saturating_add(data_size).min(bytes.len());
    let mut masters = Vec::new();
    let mut version = None;
    while offset + 6 <= end
    {
        let kind = &bytes[offset..offset + 4];
        let size = u16::from_le_bytes([bytes[offset + 4], bytes[offset + 5]]) as usize;
        let start = offset + 6;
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
        else if kind == b"HEDR" && data.len() >= 4
        {
            let value = f32::from_le_bytes([data[0], data[1], data[2], data[3]]);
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
        dependencies,
    });
}

/// Read dependency/ordering metadata from the package's own manifests. These
/// are the well-known formats modding ecosystems already publish; reading them
/// replaces readme guessing with declared facts, and the generic dependency and
/// load-order models can consume them whichever game the package belongs to.
pub(crate) fn collect_package_metadata(
    package: &Path,
    entries: &[PackageEntry],
) -> Vec<PackageMetadata>
{
    let mut metadata = Vec::new();
    for entry in entries.iter().filter(|entry| !entry.is_dir)
    {
        let lower = entry.path.to_ascii_lowercase();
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
            match read_package_bytes_file(package, &entry.path, MAX_PLUGIN_HEADER_BYTES)
            {
                Ok(Some(bytes)) => {
                    if let Some(parsed) = parse_bethesda_plugin(&bytes, &entry.path)
                    {
                        metadata.push(parsed);
                    }
                }
                Ok(None) => {}
                Err(err) => log_warn!("could not read plugin {}: {err}", entry.path),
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
        name: description,
        version: format,
        dependencies: Vec::new(),
    });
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
        dependencies,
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
        let mandatory = dependency
            .get("mandatory")
            .map(|value| value.eq_ignore_ascii_case("true"))
            .unwrap_or(true);
        let ordering = dependency
            .get("ordering")
            .map(|value| value.to_ascii_uppercase())
            .unwrap_or_default();
        let kind = if !mandatory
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
        dependencies,
    });
}

fn unquote_toml(value: &str) -> String
{
    let trimmed = value.trim();
    if trimmed.len() >= 2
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

    fn subrecord(kind: &[u8; 4], data: &[u8]) -> Vec<u8>
    {
        let mut bytes = kind.to_vec();
        bytes.extend_from_slice(&(data.len() as u16).to_le_bytes());
        bytes.extend_from_slice(data);
        return bytes;
    }

    fn bethesda_plugin(masters: &[&str]) -> Vec<u8>
    {
        let mut data = Vec::new();
        let mut hedr = 1.7f32.to_le_bytes().to_vec();
        hedr.extend_from_slice(&[0u8; 8]);
        data.extend(subrecord(b"HEDR", &hedr));
        for master in masters
        {
            let mut name = master.as_bytes().to_vec();
            name.push(0);
            data.extend(subrecord(b"MAST", &name));
        }
        let mut header = b"TES4".to_vec();
        header.extend_from_slice(&(data.len() as u32).to_le_bytes());
        header.extend_from_slice(&0u32.to_le_bytes());
        header.extend_from_slice(&[0u8; 12]);
        header.extend_from_slice(&data);
        return header;
    }

    #[test]
    fn bethesda_plugin_masters_become_ordering_declarations()
    {
        let bytes = bethesda_plugin(&["Skyrim.esm", "Update.esm"]);
        let metadata = parse_bethesda_plugin(&bytes, "Mods/Example.esp").expect("parse plugin");
        assert_eq!(metadata.format, "bethesda");
        assert_eq!(metadata.id.as_deref(), Some("Example"));
        assert_eq!(metadata.version.as_deref(), Some("1.7"));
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

    #[test]
    fn resource_pack_metadata_records_format_and_description()
    {
        let metadata = parse_resource_pack_metadata(
            r#"{"pack":{"pack_format":34,"description":"Better Textures"}}"#,
            "pack.mcmeta",
        )
        .expect("parse pack");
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
        let metadata = parse_fabric_metadata(text, "fabric.mod.json").expect("parse");
        assert_eq!(metadata.id.as_deref(), Some("examplemod"));
        assert_eq!(metadata.version.as_deref(), Some("2.0.1"));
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
        let metadata = parse_forge_metadata(text, "META-INF/mods.toml", "forge").expect("parse");
        assert_eq!(metadata.id.as_deref(), Some("examplemod"));
        assert_eq!(metadata.name.as_deref(), Some("Example Forge Mod"));
        assert_eq!(metadata.version.as_deref(), Some("1.4.0"));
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
}
