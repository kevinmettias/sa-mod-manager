mod archive_entry_fields;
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
mod summary;

pub use archive_entry_fields::ArchiveEntryFields;
pub use entry_classification_state::EntryClassificationState;
pub use kind::{Kind as PackageKind, MultiVolumePart, external_container, multi_volume_part}; // facade-alias: allow: the child module names the general type; the alias is the package-qualified public name this facade publishes
pub use manifest_root::ManifestInstallRoot;
pub use manual_payload::ManualPayload;
pub use nested::NestedArchiveInfo;
pub use metadata::{DeclaredDependency, PackageMetadata};
pub use readme::ReadmeDocument;
pub use readme_instruction::{
    ReadmeAction, ReadmeInsight, ReadmeInsightKind, ReadmeInstruction,
};
pub use reference::Reference as PackageRef; // facade-alias: allow: the child module names the general type; the alias is the package-qualified public name this facade publishes
pub use report::Report as PackageReport; // facade-alias: allow: the child module names the general type; the alias is the package-qualified public name this facade publishes
pub use summary::Summary as PackageSummary; // facade-alias: allow: the child module names the general type; the alias is the package-qualified public name this facade publishes
