mod archive_entry_fields;
mod entry;
mod entry_classification_state;
mod kind;
mod manifest_root;
mod manual_payload;
mod nested;
mod metadata;
mod readme;
mod readme_instruction;
mod reference;
mod report;
mod shape;
mod summary;

pub(crate) use archive_entry_fields::ArchiveEntryFields;
pub(crate) use entry::Entry as PackageEntry; // facade-alias: allow: the child module names the general type; the alias is the package-qualified public name this facade publishes
pub(crate) use entry_classification_state::EntryClassificationState;
pub(crate) use kind::{Kind as PackageKind, MultiVolumePart, external_container, multi_volume_part}; // facade-alias: allow: the child module names the general type; the alias is the package-qualified public name this facade publishes
pub(crate) use manifest_root::ManifestInstallRoot;
pub(crate) use manual_payload::ManualPayload;
pub(crate) use nested::NestedArchiveInfo;
pub(crate) use metadata::{DeclaredDependency, PackageMetadata};
pub(crate) use readme::ReadmeDocument;
pub(crate) use readme_instruction::{
    ReadmeAction, ReadmeInsight, ReadmeInsightKind, ReadmeInstruction,
};
pub(crate) use reference::Reference as PackageRef; // facade-alias: allow: the child module names the general type; the alias is the package-qualified public name this facade publishes
pub(crate) use report::Report as PackageReport; // facade-alias: allow: the child module names the general type; the alias is the package-qualified public name this facade publishes
pub(crate) use shape::{PackageShape, PackageShapeRule, classify_package_shape, classify_package_shape_with};
pub(crate) use summary::Summary as PackageSummary; // facade-alias: allow: the child module names the general type; the alias is the package-qualified public name this facade publishes
