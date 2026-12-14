//! `profile-display`: the profile's display title and description.

use super::{AppError, default_game_root_path, usage_error, GAME_FLAG, PathBuf, GAME_FLAG_REQUIRES_PATH, safe_name, set_profile_display, read_profile_display, print_json_report};

pub(in crate::cli) fn handle_profile_display_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut name: Option<String> = None;
    let mut title: Option<String> = None;
    let mut description: Option<String> = None;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--title" =>
            {
                title = Some(iter.next().ok_or_else(|| usage_error("--title needs text"))?);
            }
            "--description" =>
            {
                description =
                    Some(iter.next().ok_or_else(|| usage_error("--description needs text"))?);
            }
            "--clear" =>
            {
                title = Some(String::new());
                description = Some(String::new());
            }
            GAME_FLAG =>
            {
                game_root = PathBuf::from(
                    iter.next().ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if name.is_some()
                {
                    return Err(usage_error("profile-display takes one profile name"));
                }
                name = Some(other.to_string());
            }
        }
    }
    let name = name.ok_or_else(|| usage_error("profile-display needs a profile name"))?;
    let safe = safe_name(&name);
    if title.is_some() || description.is_some()
    {
        set_profile_display(&game_root, &safe, title.as_deref(), description.as_deref())?;
    }
    let display = read_profile_display(&game_root, &safe)?;
    if json
    {
        print_json_report(&serde_json::json!({
            "profile": safe,
            "title": display.title,
            "description": display.description,
        }))?;
    }
    else
    {
        println!("profile: {safe}");
        println!(
            "title: {}",
            display.title.as_deref().unwrap_or("(derived from id)")
        );
        if let Some(description) = display.description.as_deref()
        {
            println!("description: {description}");
        }
    }
    return Ok(());
}
