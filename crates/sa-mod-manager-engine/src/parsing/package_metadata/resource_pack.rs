//! Minecraft resource/data pack `pack.mcmeta` reader: pack format and display description.

use super::{PackageMetadata, metadata_version_text};

/// A Minecraft resource/data pack declares only its pack format and a display
/// description; recording it identifies the ecosystem even though there are no
/// dependencies to resolve.
pub(super) fn parse_resource_pack_metadata(text: &str, source: &str) -> Option<PackageMetadata>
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
        format: crate::model::MetadataFormat::MinecraftPack,
        id: None,
        name: description.clone(),
        version: format,
        description,
        author: None,
        dependencies: Vec::new(),
        screenshot: None,
    });
}
