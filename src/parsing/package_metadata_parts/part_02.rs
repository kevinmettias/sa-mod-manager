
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
