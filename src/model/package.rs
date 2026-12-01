mod archive_entry_fields;
mod entry;
mod entry_classification_state;
mod kind;
mod manifest_root;
mod manual_payload;
mod nested;
mod package_metadata;
mod readme;
mod readme_instruction;
mod reference;
mod report;
mod shape;
mod summary;

pub(crate) use archive_entry_fields::ArchiveEntryFields;
pub(crate) use entry::Entry as PackageEntry;
pub(crate) use entry_classification_state::EntryClassificationState;
pub(crate) use kind::{Kind as PackageKind, MultiVolumePart, external_container, multi_volume_part};
pub(crate) use manifest_root::ManifestInstallRoot;
pub(crate) use manual_payload::ManualPayload;
pub(crate) use nested::NestedArchiveInfo;
pub(crate) use package_metadata::{DeclaredDependency, PackageMetadata};
pub(crate) use readme::ReadmeDocument;
pub(crate) use readme_instruction::{
    ReadmeAction, ReadmeInsight, ReadmeInsightKind, ReadmeInstruction,
};
pub(crate) use reference::Reference as PackageRef;
pub(crate) use report::Report as PackageReport;
pub(crate) use shape::{PackageShape, classify_package_shape};
pub(crate) use summary::Summary as PackageSummary;
