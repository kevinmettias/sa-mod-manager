//! `experiment bundle`: retain a specification, record and verification manifest bundle.

use super::{AppError, default_game_root_path, PathBuf, usage_error, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, safe_name, read_active_profile, export_experiment_bundle, print_json_report};

pub(in crate::cli) fn handle_experiment_bundle_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--output" =>
            {
                output = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--output needs a path"))?,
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
                    return Err(usage_error("experiment bundle takes one profile"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let report =
        export_experiment_bundle(&game_root, &profile, output.as_deref())?;
    if json
    {
        print_json_report(&report)?;
        if !report.matches
        {
            return Err(usage_error(
                "experiment bundle was written, but the record did not verify",
            ));
        }
        return Ok(());
    }
    println!("experiment bundle: {}", report.directory);
    println!("specification: {}", report.specification);
    println!("record: {}", report.record);
    println!("manifest: {} ({})", report.manifest, report.manifest_digest);
    println!(
        "verification: {}",
        if report.matches { "matches" } else { "does not match" }
    );
    for note in &report.notes
    {
        println!("  {note}");
    }
    if !report.matches
    {
        return Err(usage_error(
            "experiment bundle was written, but the record did not verify",
        ));
    }
    return Ok(());
}
