use crate::prelude::*;
use super::content_identity::sha256_bytes;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentMod
{
    pub(crate) id: String,
    pub(crate) enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) source_tree_sha256: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentArtifact
{
    pub(crate) provider: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) format: Option<String>,
    pub(crate) sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) emulator_context: Option<super::artifact_inspect::EmulatorContext>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentSaveMetadata
{
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) slot: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) money: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) missions: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentAttempt
{
    pub(crate) revision: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) label: Option<String>,
    pub(crate) captured_unix: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) provider: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct ExperimentResult
{
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) revision: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) changed: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) added: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) removed: Option<usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentSession
{
    pub(crate) session_id: String,
    pub(crate) state: String,
    pub(crate) backend: String,
    pub(crate) save_set: String,
    pub(crate) revision: String,
    pub(crate) started_unix: u64,
    pub(crate) updated_unix: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) game_pid: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) game_exit_code: Option<i64>,
    #[serde(flatten)]
    pub(crate) result: ExperimentResult,
}

/// The observed execution of the environment: a managed save session, not the
/// environment specification that was requested.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentExecution
{
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) session: Option<ExperimentSession>,
}

/// The environment inputs an experiment requests, without observations such as
/// built/stale state or a detected game-version change.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentEnvironmentInputs
{
    pub(crate) mode: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) recipe_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) game_version: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub(crate) struct ExperimentDesign
{
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) hypothesis: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) intervention: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) independent_variables: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) controls: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) measurements: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) validity_criteria: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentSaveSelection
{
    pub(crate) name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) revision: Option<String>,
    /// Content identity of the selected revision's files, independent of the
    /// set name and revision id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) content_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) linked_artifacts: Vec<ExperimentArtifact>,
}

/// An experiment specification is what the operator asks to run: the profile,
/// the environment inputs it requires, the save revision and artifacts it names,
/// and the mod sources it expects. It is separate from the environment record
/// (observed state) and from the execution record (a session that ran).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentSpecification
{
    pub(crate) version: u32,
    pub(crate) generated_unix: u64,
    pub(crate) profile: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) profile_manifest_hash: Option<String>,
    pub(crate) environment: ExperimentEnvironmentInputs,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) save: Option<ExperimentSaveSelection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) design: Option<ExperimentDesign>,
    pub(crate) mods: Vec<ExperimentMod>,
    /// SHA-256 over the specification without this field.
    pub(crate) digest: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ExperimentSpecificationReport
{
    pub(crate) path: String,
    pub(crate) specification: ExperimentSpecification,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum ExperimentOutcome
{
    Confirmed,
    Refuted,
    Inconclusive,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub(crate) struct ExperimentResults
{
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) observations: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) outcome: Option<ExperimentOutcome>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) conclusion: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) evidence: Vec<String>,
    pub(crate) recorded_unix: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentSaveSet
{
    pub(crate) name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) active_revision: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) capture_provider: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) capture_format: Option<String>,
    /// Content identity of the active revision, when one is selected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) content_sha256: Option<String>,
    /// External artifacts linked to the active revision (hashes only; their
    /// paths stay with the owning tool).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) linked_artifacts: Vec<ExperimentArtifact>,
    /// Labelled revisions in the set, as experiment attempts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) attempts: Vec<ExperimentAttempt>,
    /// Semantic GTA SA save state for the active revision, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) save: Option<ExperimentSaveMetadata>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentEnvironment
{
    pub(crate) mode: String,
    pub(crate) built: bool,
    pub(crate) stale: bool,
    #[serde(default)]
    pub(crate) game_version_changed: bool,
    #[serde(default)]
    pub(crate) write_isolated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) recipe_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) game_version: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentRecord
{
    pub(crate) version: u32,
    pub(crate) generated_unix: u64,
    pub(crate) manager_version: String,
    pub(crate) game_root: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) adapter: Option<String>,
    pub(crate) profile: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) profile_manifest_hash: Option<String>,
    pub(crate) environment: ExperimentEnvironment,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) specification: Option<ExperimentSpecification>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) execution: Option<ExperimentExecution>,
    /// Operator-recorded observations and conclusions. Evidence, not identity:
    /// excluded from the environment digest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) results: Option<ExperimentResults>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) save_set: Option<ExperimentSaveSet>,
    pub(crate) mods: Vec<ExperimentMod>,
    /// SHA-256 over the canonical record without this field.
    pub(crate) digest: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentReport
{
    pub(crate) path: String,
    pub(crate) record: ExperimentRecord,
}

fn experiment_design_path(game_root: &Path, profile_name: &str) -> PathBuf
{
    return state_directory(game_root)
        .join("experiments")
        .join(format!("{}-design.json", safe_name(profile_name)));
}

/// The operator-authored methodology for this profile, if one was recorded.
/// The manager does not invent a hypothesis or a measurement procedure.
pub(crate) fn read_experiment_design(
    game_root: &Path,
    profile_name: &str,
) -> Result<Option<ExperimentDesign>, AppError>
{
    let path = experiment_design_path(game_root, profile_name);
    let Ok(text) = read_capped(&path, MAX_CONTROL_FILE_BYTES)
    else
    {
        return Ok(None);
    };
    return serde_json::from_str(&text)
        .map(Some)
        .map_err(|err| AppError::Usage(format!("invalid experiment design {}: {err}", path.display())));
}

pub(crate) fn write_experiment_design(
    game_root: &Path,
    profile_name: &str,
    design: &ExperimentDesign,
) -> Result<PathBuf, AppError>
{
    let path = experiment_design_path(game_root, profile_name);
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(design)
        .map_err(|err| AppError::Tool(format!("serialize experiment design: {err}")))?;
    write_text_atomic(&path, &format!("{text}\n"))?;
    return Ok(path);
}

/// Content identity of a save revision: the files under each root, their
/// relative paths, sizes and hashes. Root labels, the set name and the revision
/// id are deliberately excluded, so independently captured identical states
/// agree.
fn save_revision_content_sha256(
    revision: &super::save_sets::SaveSetRevision,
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

fn experiment_results_path(game_root: &Path, profile_name: &str) -> PathBuf
{
    return state_directory(game_root)
        .join("experiments")
        .join(format!("{}-results.json", safe_name(profile_name)));
}

pub(crate) fn read_experiment_results(
    game_root: &Path,
    profile_name: &str,
) -> Result<Option<ExperimentResults>, AppError>
{
    let path = experiment_results_path(game_root, profile_name);
    let Ok(text) = read_capped(&path, MAX_CONTROL_FILE_BYTES)
    else
    {
        return Ok(None);
    };
    return serde_json::from_str(&text)
        .map(Some)
        .map_err(|err| AppError::Usage(format!("invalid experiment results {}: {err}", path.display())));
}

pub(crate) fn write_experiment_results(
    game_root: &Path,
    profile_name: &str,
    results: &ExperimentResults,
) -> Result<PathBuf, AppError>
{
    let path = experiment_results_path(game_root, profile_name);
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let mut results = results.clone();
    if results.recorded_unix == 0
    {
        results.recorded_unix = unix_now();
    }
    let text = serde_json::to_string_pretty(&results)
        .map_err(|err| AppError::Tool(format!("serialize experiment results: {err}")))?;
    write_text_atomic(&path, &format!("{text}\n"))?;
    return Ok(path);
}
