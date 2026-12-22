use super::*;
use super::bethesda_plugin::{U32_BYTES, parse_bethesda_plugin};

/// Fixture values: the plugin under judgment is what these name.
const SAMPLE_HEIGHT: f32 = 1.7;
const SAMPLE_HEDR_PADDING_BYTES: usize = 8;
const SAMPLE_HEADER_PADDING_BYTES: usize = 12;

#[test]
fn platform_dependencies_follow_the_metadata_ecosystem()
{
    let fabric = ecosystem_platform_dependencies(crate::model::MetadataFormat::Fabric);
    assert!(fabric.contains(&"fabricloader"));
    assert!(!fabric.contains(&"forge"));
    let forge = ecosystem_platform_dependencies(crate::model::MetadataFormat::Forge);
    assert!(forge.contains(&"forge"));
    assert!(!forge.contains(&"fabricloader"));
    let neoforge = ecosystem_platform_dependencies(crate::model::MetadataFormat::NeoForge);
    assert!(neoforge.contains(&"neoforge"));
    assert!(!neoforge.contains(&"forge"));
    assert!(ecosystem_platform_dependencies(crate::model::MetadataFormat::Bethesda).is_empty());
}

#[test]
fn fluffy_modinfo_names_the_mod()
{
    let text = "; comment\nname: Sherry with pink clothes\ndescription: Turns Sherry pink: really.\nauthor: Someone\nversion: v1.0\n";
    let parsed = parse_fluffy_modinfo(text, "Mod/modinfo.ini").fixture("modinfo parses");
    assert_eq!(parsed.format, crate::model::MetadataFormat::FluffyModinfo);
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
    assert_eq!(metadata.format, crate::model::MetadataFormat::Bethesda);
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
        .all(|dependency| dependency.kind == crate::model::DeclaredDependencyKind::After && dependency.mandatory));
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
    assert_eq!(metadata.format, crate::model::MetadataFormat::MinecraftPack);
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
            && dependency.kind == crate::model::DeclaredDependencyKind::Requires
            && dependency.mandatory
    }));
    assert!(metadata.dependencies.iter().any(|dependency| {
        dependency.id == "badmod" && dependency.kind == crate::model::DeclaredDependencyKind::Conflicts
    }));
    assert!(metadata.dependencies.iter().any(|dependency| {
        dependency.id == "jei" && dependency.kind == crate::model::DeclaredDependencyKind::Suggests && !dependency.mandatory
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
    let metadata = parse_forge_metadata(text, "META-INF/mods.toml", crate::model::MetadataFormat::Forge).fixture("parse");
    assert_eq!(metadata.id.as_deref(), Some("examplemod"));
    assert_eq!(metadata.name.as_deref(), Some("Example Forge Mod"));
    assert_eq!(metadata.version.as_deref(), Some("1.4.0")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
    assert!(metadata
        .dependencies
        .iter()
        .any(|dependency| dependency.id == "othermod" && dependency.kind == crate::model::DeclaredDependencyKind::After));
    assert!(metadata.dependencies.iter().any(|dependency| {
        dependency.id == "optionalmod" && dependency.kind == crate::model::DeclaredDependencyKind::Suggests
    }));
    assert!(metadata.dependencies.iter().any(|dependency| {
        dependency.id == "forge" && dependency.kind == crate::model::DeclaredDependencyKind::Requires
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
    let metadata = parse_forge_metadata(text, "META-INF/neoforge.mods.toml", crate::model::MetadataFormat::NeoForge).fixture("parse");
    let kind = |id: &str| {
        let dependency = metadata
            .dependencies
            .iter()
            .find(|dependency| dependency.id == id)
            .fixture("dependency");
        return (dependency.kind, dependency.mandatory);
    };
    assert_eq!(kind("neoforge"), (crate::model::DeclaredDependencyKind::Requires, true));
    assert_eq!(kind("jei"), (crate::model::DeclaredDependencyKind::Suggests, false));
    assert_eq!(kind("rivalmod"), (crate::model::DeclaredDependencyKind::Conflicts, true));
    assert_eq!(kind("oldmod"), (crate::model::DeclaredDependencyKind::Discourages, false));
}
