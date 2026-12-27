use crate::prelude::*;
use super::save_inspect::SaveMetadata;

mod directory_layout;
mod object_store;
mod index_files;
mod manifests;
mod revision_store;
mod creation;
mod capture;
mod revision_import;
mod artifact_links;
mod revision_labels;
mod revision_activation;
mod restore;
mod revision_diff;
mod object_gc;
mod profile_binding;
mod set_save;
mod folder_holder;
mod save_times;
mod set_lock;

pub(crate) use self::directory_layout::{save_sets_root, revision_directory};
use self::directory_layout::{index_path, meta_path};
pub use self::object_store::save_objects_root;
#[cfg(test)]
use self::object_store::{save_object_path, ensure_save_object};
use self::object_store::{ensure_objects_from_manifest, save_content_store};
pub use self::index_files::{read_save_set_index, is_save_set_present, list_save_sets};
pub(crate) use self::index_files::{write_save_set_index, find_revision};
use self::index_files::{write_meta, read_meta, read_summary};
pub(crate) use self::set_lock::SetLock;
pub(crate) use self::manifests::{is_cloud_sync_path, is_unowned_save_path, manifest_for_root, manifest_for_roots, copy_manifest_files, manifest_differences, manifests_content_equal};
pub(crate) use self::save_times::{apply_manifest_timestamps, file_mtime_nanos, set_file_mtime_nanos};
pub(crate) use self::save_times::{DatedSave, SaveRecency, are_written_together, effective_mtimes};
#[cfg(test)]
pub(crate) use self::save_times::sample_gta_iv_save_bytes;
use self::manifests::is_manifest_path_safe;
pub use self::folder_holder::FolderHolder;
pub(crate) use self::folder_holder::{is_reachable, HoldingSet};
pub use self::set_save::SetSave;
pub(crate) use self::set_save::EDITED_REVISION;
pub use self::set_save::{ListedSetSave, saves_of_revision};
pub(crate) use self::revision_store::is_revision_present;
use self::revision_store::{revision_id, RevisionStore, save_metadata_from_roots, store_revision, revision_from_roots};
pub use self::creation::{NewSaveSetSource, create_save_set, BranchSaveSet, branch_save_set};
pub use self::capture::{CaptureOptions, CaptureRequest, capture_save_set};
pub(crate) use self::capture::capture_save_set_with_options;
pub use self::revision_import::{ImportSaveRevision, import_save_revision};
pub use self::artifact_links::{SaveArtifactLink, SaveArtifactKey, link_save_artifact, unlink_save_artifact};
pub use self::revision_labels::{RevisionLabel, label_save_revision};
pub use self::revision_activation::activate_save_revision;
pub(crate) use self::restore::{replace_root_from_sources, materialize_revision};
pub use self::revision_diff::diff_save_revisions;
pub use self::revision_diff::SaveSetDiff;
pub use self::object_gc::prune_save_objects;
pub use self::profile_binding::{profile_save_set, set_profile_save_set, ensure_environment_vault};
pub use self::profile_binding::default_vault_name;

/// A save set is an independently managed save progression. It is deliberately
/// not tied to a mod profile: several profiles may bind the same set, and one
/// profile may switch between sets.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct SaveSetMeta
{
    pub version: u32,
    pub name: String,
    pub created_unix: u64,
    pub updated_unix: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub origin: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveFileManifest
{
    /// Forward-slash path relative to the save root.
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
    /// Modification time as nanoseconds since the Unix epoch, as captured and
    /// ordered for GTA IV saves (see `save_times`). Absent on manifests written
    /// before modification times were recorded; materializing falls back to
    /// the live file's time and the save's in-game recency.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) mtime_unix_nanos: Option<u64>,
}

/// An external artifact (input recording, machine state, transcript) linked to
/// a save revision. The path stays where its owning tool keeps it; the hash
/// makes the reference verifiable.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkedArtifact
{
    pub provider: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// Whether the artifact passed its provider's format validation. Absent on
    /// links recorded before validation existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) format_valid: Option<bool>,
    /// Validation notes, including the explicit statement that an opaque
    /// artifact was hashed but not interpreted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) format_notes: Vec<String>,
    /// Core/image/configuration context supplied beside an emulator state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emulator_context: Option<super::artifact_inspect::EmulatorContext>,
    pub path: String,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SaveRootManifest
{
    pub label: String,
    pub files: Vec<SaveFileManifest>,
    pub total_bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SaveSetRevision
{
    pub id: String,
    pub captured_unix: u64,
    pub reason: String,
    /// `live`, `empty`, `branch`, `external`, `session`, `recovered` or `edited`.
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// A user milestone, for example "Before Mission 12".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// What produced this revision: `save-file` for a live file capture, or a
    /// future provider such as `runtime`, `emulator`, `input-lab` or `xvpe`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capture_provider: Option<String>,
    /// Provider-specific format (for example a runtime checkpoint layout).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capture_format: Option<String>,
    /// External experiment artifacts linked to this revision (for example an
    /// Input Lab recording), identified by provider, format and content hash.
    /// The manager records provenance but does not copy the artifact.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub linked_artifacts: Vec<LinkedArtifact>,
    /// Semantic fields read from a checksum-valid GTA SA save at capture time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_metadata: Option<SaveMetadata>,
    pub roots: Vec<SaveRootManifest>,
    pub file_count: usize,
    pub total_bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SaveSetIndex
{
    pub version: u32,
    pub name: String,
    pub revisions: Vec<SaveSetRevision>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<String>,
    /// The live save roots as this manager left them after the last managed
    /// session. Whose saves the folder holds, and what changed in it since, is
    /// `FolderHolder`'s to say; this is where it looks without a record.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) last_live: Option<Vec<SaveRootManifest>>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SaveSetSummary
{
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub revisions: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<String>,
    pub updated_unix: u64,
}

/// One root passed by the caller, with the label stored in the set.
#[derive(Clone, Copy, Debug)]
pub struct SaveRootSource<'a>
{
    pub label: &'a str,
    pub path: &'a Path,
}

/// One save set and revision to operate on.
pub struct SaveRevisionTarget<'a>
{
    pub game_root: &'a Path,
    pub set: &'a str,
    pub revision_id: &'a str,
}

#[cfg(test)]
mod tests;
