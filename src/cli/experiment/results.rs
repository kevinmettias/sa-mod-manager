//! `experiment results`: show or record an experiment's observations, outcome, conclusion and evidence.

use super::{AppError, default_game_root_path, PathBuf, usage_error, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, safe_name, read_active_profile, read_experiment_results, print_json_report, ErrorContext, read_capped, MAX_CONTROL_FILE_BYTES, ExperimentResults, write_experiment_results};

pub(in crate::cli) fn handle_experiment_results_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut file: Option<PathBuf> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--file" =>
            {
                file = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--file needs a path"))?,
                ));
            }
            GAME_FLAG =>
            {
                game_root = PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if profile.is_some()
                {
                    return Err(usage_error("experiment results takes one profile"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let Some(file) = file
    else
    {
        let results = read_experiment_results(&game_root, &profile)?;
        if json
        {
            print_json_report(&serde_json::json!({
                "profile": profile,
                "results": results,
            }))?;
            return Ok(());
        }
        match results
        {
            Some(results) =>
            {
                println!(
                    "experiment results for {profile}: {}\n",
                    serde_json::to_string_pretty(&results)
                        .unwrap_or_else(|_| "(unreadable)".to_string())
                );
            }
            None =>
            {
                println!(
                    "no experiment results for {profile}; pass --file <results.json> to record observations, outcome, conclusion and evidence"
                );
            }
        }
        return Ok(());
    };
    let text = read_capped(&file, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read experiment results {}", file.display()))?;
    let results: ExperimentResults = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid experiment results: {err}")))?;
    let path = write_experiment_results(&game_root, &profile, &results)?;
    if json
    {
        print_json_report(&serde_json::json!({
            "profile": profile,
            "path": path.display().to_string(),
            "results": results,
        }))?;
        return Ok(());
    }
    println!(
        "experiment results for {profile} written to {}",
        path.display()
    );
    return Ok(());
}
