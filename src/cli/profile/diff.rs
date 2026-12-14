//! `profile-diff`: the differences between two profiles.

use super::{AppError, PathBuf, usage_error, default_game_root_path, safe_name, print_json_report};

pub(in crate::cli) const PROFILE_DIFF_PROFILES: usize = 2;

pub(in crate::cli) fn handle_profile_diff_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut game_root: Option<PathBuf> = None;
    let mut names: Vec<String> = Vec::new();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--game" =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--game needs a path"))?;
                game_root = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other => names.push(other.to_string()),
        }
    }
    if names.len() != PROFILE_DIFF_PROFILES
    {
        return Err(usage_error("profile-diff needs two profile names: <left> <right>"));
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    let left = safe_name(&names[0]);
    let right = safe_name(&names[1]);
    let report = crate::workspace::collect_profile_diff(&game_root, &left, &right)?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("{}", crate::workspace::render_profile_diff(&report));
    return Ok(());
}
