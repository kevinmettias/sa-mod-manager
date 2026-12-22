//! Fabric `fabric.mod.json` reader: id, display fields and depends/breaks/suggests declarations.

use super::{PackageMetadata, DeclaredDependency, metadata_version_text, json_text_value, json_authors};

pub(super) fn parse_fabric_metadata(text: &str, source: &str) -> Option<PackageMetadata>
{
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let mut dependencies = Vec::new();
    for (field, kind, mandatory) in [
        ("depends", crate::model::DeclaredDependencyKind::Requires, true),
        ("breaks", crate::model::DeclaredDependencyKind::Conflicts, true),
        ("suggests", crate::model::DeclaredDependencyKind::Suggests, false),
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
                kind,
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
        format: crate::model::MetadataFormat::Fabric,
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
