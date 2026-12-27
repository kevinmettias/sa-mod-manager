//! `experiment verify`: compare a saved experiment record with the current environment.

use super::{AppError, default_game_root_path, PathBuf, GAME_FLAG, usage_error, GAME_FLAG_REQUIRES_PATH, verify_experiment, print_json_report};

pub(in crate::cli) fn handle_experiment_verify_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut record: Option<PathBuf> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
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
                if record.is_some()
                {
                    return Err(usage_error("experiment verify takes one record path"));
                }
                record = Some(PathBuf::from(other));
            }
        }
    }
    let record = record.ok_or_else(|| usage_error("experiment verify needs a record path"))?;
    let report = verify_experiment(&game_root, &record)?;
    if json
    {
        print_json_report(&report)?;
    }
    else
    {
        println!("record: {}", report.path);
        println!("profile: {}", report.profile);
        println!("match: {}", report.matches);
        println!("expected: {}", report.expected_digest);
        println!("actual:   {}", report.actual_digest);
        for note in &report.notes
        {
            println!("  {note}");
        }
    }
    if !report.matches
    {
        return Err(AppError::Tool(format!(
            "experiment record {} does not match the current environment ({} difference(s))",
            report.path,
            report.notes.len()
        )));
    }
    return Ok(());
}
