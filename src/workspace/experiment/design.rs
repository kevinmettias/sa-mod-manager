//! The operator-authored experiment design (hypothesis, controls, measurements), read from and written to the profile's state.

use super::{Serialize, Deserialize, Path, AppError, read_capped, MAX_CONTROL_FILE_BYTES, PathBuf, fs, write_text_atomic, state_directory, safe_name};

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

pub(super) fn experiment_design_path(game_root: &Path, profile_name: &str) -> PathBuf
{
    return state_directory(game_root)
        .join("experiments")
        .join(format!("{}-design.json", safe_name(profile_name)));
}
