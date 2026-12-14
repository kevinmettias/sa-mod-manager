//! Operator-recorded experiment results: observations, outcome, conclusion and evidence.

use super::{Serialize, Deserialize, Path, AppError, read_capped, MAX_CONTROL_FILE_BYTES, PathBuf, fs, unix_now, write_text_atomic, state_directory, safe_name};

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

pub(super) fn experiment_results_path(game_root: &Path, profile_name: &str) -> PathBuf
{
    return state_directory(game_root)
        .join("experiments")
        .join(format!("{}-results.json", safe_name(profile_name)));
}
