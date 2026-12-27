//! `experiment spec`: write the experiment specification.

use super::{AppError, default_game_root_path, PathBuf, usage_error, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, safe_name, read_active_profile, export_experiment_specification, print_json_report};

pub(in crate::cli) fn handle_experiment_spec_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut output: Option<PathBuf> = None;
    let mut profile: Option<String> = None;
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
                    return Err(usage_error("experiment spec takes one profile"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let report =
        export_experiment_specification(&game_root, &profile, output.as_deref())?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    let specification = &report.specification;
    println!("experiment specification: {}", report.path);
    println!("digest: {}", specification.digest);
    println!(
        "profile: {} environment: {} (recipe {}, game version {})",
        specification.profile,
        specification.environment.mode,
        specification.environment.recipe_sha256.as_deref().unwrap_or("missing"),
        specification.environment.game_version.as_deref().unwrap_or("unrecorded")
    );
    println!(
        "mods: {}; save selection: {}",
        specification.mods.len(),
        specification
            .save
            .as_ref()
            .map(|save| format!(
                "{} revision {}",
                save.name,
                save.revision.as_deref().unwrap_or("(none)")
            ))
            .unwrap_or_else(|| "(none)".to_string())
    );
    return Ok(());
}
