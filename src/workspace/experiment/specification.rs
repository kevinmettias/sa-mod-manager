//! The experiment specification: what the operator asks to run, collected and exported apart from observed state.

use super::{Serialize, Deserialize, ExperimentArtifact, ExperimentDesign, ExperimentMod, Path, AppError, collect_experiment_record, state_directory, safe_name, unix_now, fs, write_text_atomic};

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

/// The specification alone: what the experiment asks to run, without observed
/// built/stale state or a session that happens to have run.
pub(crate) fn collect_experiment_specification(
    game_root: &Path,
    profile_name: &str,
) -> Result<ExperimentSpecification, AppError>
{
    let record = collect_experiment_record(game_root, profile_name)?;
    return record
        .specification
        .ok_or_else(|| AppError::Tool("experiment specification was not collected".to_string()));
}

/// Write the specification as JSON (default: `.sa-mod-manager/experiments/`).
pub(crate) fn export_experiment_specification(
    game_root: &Path,
    profile_name: &str,
    output: Option<&Path>,
) -> Result<ExperimentSpecificationReport, AppError>
{
    let specification = collect_experiment_specification(game_root, profile_name)?;
    let path = output.map(Path::to_path_buf).unwrap_or_else(|| {
        state_directory(game_root)
            .join("experiments")
            .join(format!(
                "{}-spec-{}.json",
                safe_name(profile_name),
                unix_now()
            ))
    });
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(&specification)
        .map_err(|err| AppError::Tool(format!("serialize experiment specification: {err}")))?;
    write_text_atomic(&path, &format!("{text}\n"))?;
    return Ok(ExperimentSpecificationReport {
        path: path.display().to_string(),
        specification,
    });
}
