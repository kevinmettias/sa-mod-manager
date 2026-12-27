//! `experiment design`: show or record the operator-authored hypothesis, variables, controls and measurements.

use super::{AppError, default_game_root_path, PathBuf, usage_error, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, safe_name, read_active_profile, read_experiment_design, print_json_report, ErrorContext, read_capped, MAX_CONTROL_FILE_BYTES, ExperimentDesign, write_experiment_design};

pub(in crate::cli) fn handle_experiment_design_command(arguments: Vec<String>) -> Result<(), AppError>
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
                    return Err(usage_error("experiment design takes one profile"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let Some(file) = file
    else
    {
        let design = read_experiment_design(&game_root, &profile)?;
        if json
        {
            print_json_report(&serde_json::json!({
                "profile": profile,
                "design": design,
            }))?;
            return Ok(());
        }
        match design
        {
            Some(design) =>
            {
                println!(
                    "experiment design for {profile}: {}\n",
                    serde_json::to_string_pretty(&design)
                        .unwrap_or_else(|_| "(unreadable)".to_string())
                );
            }
            None =>
            {
                println!(
                    "no experiment design for {profile}; pass --file <design.json> to record the hypothesis, intervention, controls, measurements and validity criteria"
                );
            }
        }
        return Ok(());
    };
    let text = read_capped(&file, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read experiment design {}", file.display()))?;
    let design: ExperimentDesign = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid experiment design: {err}")))?;
    let path = write_experiment_design(&game_root, &profile, &design)?;
    if json
    {
        print_json_report(&serde_json::json!({
            "profile": profile,
            "path": path.display().to_string(),
            "design": design,
        }))?;
        return Ok(());
    }
    println!(
        "experiment design for {profile} written to {}",
        path.display()
    );
    return Ok(());
}
