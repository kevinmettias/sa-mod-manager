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

pub(crate) use self::directory_layout::{save_sets_root, revision_directory};
use self::directory_layout::{index_path, meta_path};
pub(crate) use self::object_store::save_objects_root;
#[cfg(test)]
use self::object_store::{save_object_path, ensure_save_object};
use self::object_store::{ensure_objects_from_manifest, save_content_store};
pub(crate) use self::index_files::{read_save_set_index, write_save_set_index, is_save_set_present, list_save_sets, find_revision};
use self::index_files::{write_meta, read_meta, read_summary};
pub(crate) use self::manifests::{is_cloud_sync_path, is_unowned_save_path, manifest_for_root, manifest_for_roots, copy_manifest_files, manifest_differences, manifests_content_equal};
pub(crate) use self::save_times::{apply_manifest_timestamps, file_mtime_nanos, set_file_mtime_nanos};
pub(crate) use self::save_times::{DatedSave, SaveRecency, effective_mtimes};
#[cfg(test)]
pub(crate) use self::save_times::sample_gta_iv_save_bytes;
use self::manifests::is_manifest_path_safe;
pub(crate) use self::folder_holder::{is_reachable, FolderHolder, HoldingSet};
pub(crate) use self::set_save::{ListedSetSave, SetSave, saves_of_revision};
pub(crate) use self::revision_store::is_revision_present;
use self::revision_store::{revision_id, RevisionStore, save_metadata_from_roots, store_revision, revision_from_roots};
pub(crate) use self::creation::{NewSaveSetSource, create_save_set, BranchSaveSet, branch_save_set};
pub(crate) use self::capture::{CaptureOptions, CaptureRequest, capture_save_set, capture_save_set_with_options};
pub(crate) use self::revision_import::{ImportSaveRevision, import_save_revision};
pub(crate) use self::artifact_links::{SaveArtifactLink, SaveArtifactKey, link_save_artifact, unlink_save_artifact};
pub(crate) use self::revision_labels::{RevisionLabel, label_save_revision};
pub(crate) use self::revision_activation::activate_save_revision;
pub(crate) use self::restore::{replace_root_from_sources, materialize_revision};
pub(crate) use self::revision_diff::{SaveSetDiff, diff_save_revisions};
pub(crate) use self::object_gc::prune_save_objects;
pub(crate) use self::profile_binding::{profile_save_set, set_profile_save_set, default_vault_name, ensure_environment_vault};

/// A save set is an independently managed save progression. It is deliberately
/// not tied to a mod profile: several profiles may bind the same set, and one
/// profile may switch between sets.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct SaveSetMeta
{
    pub(crate) version: u32,
    pub(crate) name: String,
    pub(crate) created_unix: u64,
    pub(crate) updated_unix: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) description: Option<String>,
    pub(crate) origin: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SaveFileManifest
{
    /// Forward-slash path relative to the save root.
    pub(crate) path: String,
    pub(crate) sha256: String,
    pub(crate) bytes: u64,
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
pub(crate) struct LinkedArtifact
{
    pub(crate) provider: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) format: Option<String>,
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
    pub(crate) emulator_context: Option<super::artifact_inspect::EmulatorContext>,
    pub(crate) path: String,
    pub(crate) sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub(crate) struct SaveRootManifest
{
    pub(crate) label: String,
    pub(crate) files: Vec<SaveFileManifest>,
    pub(crate) total_bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct SaveSetRevision
{
    pub(crate) id: String,
    pub(crate) captured_unix: u64,
    pub(crate) reason: String,
    /// `live`, `empty`, `branch`, `external`, `session`, `recovered` or `edited`.
    pub(crate) source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) parent: Option<String>,
    /// A user milestone, for example "Before Mission 12".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) label: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) tags: Vec<String>,
    /// What produced this revision: `save-file` for a live file capture, or a
    /// future provider such as `runtime`, `emulator`, `input-lab` or `xvpe`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) capture_provider: Option<String>,
    /// Provider-specific format (for example a runtime checkpoint layout).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) capture_format: Option<String>,
    /// External experiment artifacts linked to this revision (for example an
    /// Input Lab recording), identified by provider, format and content hash.
    /// The manager records provenance but does not copy the artifact.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) linked_artifacts: Vec<LinkedArtifact>,
    /// Semantic fields read from a checksum-valid GTA SA save at capture time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) save_metadata: Option<SaveMetadata>,
    pub(crate) roots: Vec<SaveRootManifest>,
    pub(crate) file_count: usize,
    pub(crate) total_bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub(crate) struct SaveSetIndex
{
    pub(crate) version: u32,
    pub(crate) name: String,
    pub(crate) revisions: Vec<SaveSetRevision>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) active: Option<String>,
    /// The live save roots as this manager left them after the last managed
    /// session. Whose saves the folder holds, and what changed in it since, is
    /// `FolderHolder`'s to say; this is where it looks without a record.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) last_live: Option<Vec<SaveRootManifest>>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveSetSummary
{
    pub(crate) name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) description: Option<String>,
    pub(crate) revisions: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) active: Option<String>,
    pub(crate) updated_unix: u64,
}

/// One root passed by the caller, with the label stored in the set.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SaveRootSource<'a>
{
    pub(crate) label: &'a str,
    pub(crate) path: &'a Path,
}

/// One save set and revision to operate on.
pub(crate) struct SaveRevisionTarget<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) set: &'a str,
    pub(crate) revision_id: &'a str,
}

#[cfg(test)]
mod tests;
