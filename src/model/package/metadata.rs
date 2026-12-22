use crate::prelude::*;

/// One dependency/conflict/ordering declaration read from a package's own
/// machine-readable metadata (Fabric JSON, Forge/NeoForge TOML).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct DeclaredDependency
{
    pub(crate) id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) version: Option<String>,
    /// What the metadata declares about this dependency.
    // typed-selection: kind
    pub(crate) kind: crate::model::DeclaredDependencyKind,
    pub(crate) mandatory: bool,
}

/// Metadata declared by the package itself, in a well-known ecosystem format.
/// This is the package-manager layer's dependency evidence: a mod that states
/// its requirements needs no readme heuristics.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct PackageMetadata
{
    /// Package-relative path of the metadata file.
    pub(crate) source: String,
    /// Which metadata format the document uses.
    // typed-selection: format
    pub(crate) format: crate::model::MetadataFormat,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) version: Option<String>,
    /// Human description declared by the package itself, when its format has
    /// one (Fluffy modinfo.ini, Fabric/Forge metadata, resource packs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) author: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) dependencies: Vec<DeclaredDependency>,
    /// Fluffy `modinfo.ini` screenshot file name, relative to the metadata file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) screenshot: Option<String>,
}
