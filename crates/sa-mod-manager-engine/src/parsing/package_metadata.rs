use crate::prelude::*;

mod dependency_semantics;
mod bethesda_plugin;
mod resource_pack;
mod fluffy_modinfo;
mod fabric_manifest;
mod json_fields;
mod forge_mods_toml;

pub(crate) use self::dependency_semantics::{ecosystem_platform_dependencies, has_requirement_declaration};
use self::bethesda_plugin::bethesda_plugin_metadata;
use self::resource_pack::parse_resource_pack_metadata;
use self::fluffy_modinfo::parse_fluffy_modinfo;
use self::fabric_manifest::parse_fabric_metadata;
use self::json_fields::{json_authors, json_text_value, metadata_version_text};
use self::forge_mods_toml::parse_forge_metadata;

const MAX_METADATA_BYTES: usize = 256 * 1024;
const MAX_BETHESDA_PLUGINS: usize = 32;
const MAX_FLUFFY_MODINFO: usize = 4;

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
                .filter(|parsed: &&PackageMetadata| parsed.format == crate::model::MetadataFormat::Bethesda)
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
                .filter(|parsed: &&PackageMetadata| parsed.format == crate::model::MetadataFormat::FluffyModinfo)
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
            crate::model::MetadataFormat::Fabric
        }
        else if lower.ends_with("neoforge.mods.toml")
        {
            crate::model::MetadataFormat::NeoForge
        }
        else if lower.ends_with("meta-inf/mods.toml")
        {
            crate::model::MetadataFormat::Forge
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
        let parsed = if format == crate::model::MetadataFormat::Fabric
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

#[cfg(test)]
mod tests;
