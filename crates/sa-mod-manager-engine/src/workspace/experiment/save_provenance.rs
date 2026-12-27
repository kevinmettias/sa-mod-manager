//! The bound save set as an experiment records it: active revision, content identity, linked artifacts, attempts and semantic save state.

use super::super::content_identity::sha256_bytes;
use super::{Serialize, Deserialize, AppError};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExperimentArtifact
{
    pub provider: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    pub sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emulator_context: Option<super::super::artifact_inspect::EmulatorContext>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExperimentSaveMetadata
{
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What else the game's plugin says about the save.
    #[serde(flatten)]
    pub facts: super::super::save_facts::SaveFacts,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentAttempt
{
    pub revision: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub captured_unix: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExperimentSaveSet
{
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_revision: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capture_provider: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capture_format: Option<String>,
    /// Content identity of the active revision, when one is selected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) content_sha256: Option<String>,
    /// External artifacts linked to the active revision (hashes only; their
    /// paths stay with the owning tool).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub linked_artifacts: Vec<ExperimentArtifact>,
    /// Labelled revisions in the set, as experiment attempts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) attempts: Vec<ExperimentAttempt>,
    /// What the active revision's save says about itself, when its plugin can read it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save: Option<ExperimentSaveMetadata>,
}

/// Content identity of a save revision: the files under each root, their
/// relative paths, sizes and hashes. Root labels, the set name and the revision
/// id are deliberately excluded, so independently captured identical states
/// agree.
pub(super) fn save_revision_content_sha256(
    revision: &super::super::save_sets::SaveSetRevision,
) -> Result<String, AppError>
{
    let canonical = serde_json::json!({
        "roots": revision.roots.iter().map(|root| serde_json::json!({
            "files": root.files.iter().map(|file| serde_json::json!({
                "path": file.path,
                "sha256": file.sha256,
                "bytes": file.bytes,
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    });
    let canonical = serde_json::to_string(&canonical)
        .map_err(|err| AppError::Tool(format!("serialize save content identity: {err}")))?;
    return Ok(sha256_bytes(canonical.as_bytes()));
}
