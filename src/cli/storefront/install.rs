//! `storefront install`: import a discovered package and optionally add it to a profile.

use super::{AppError, default_game_root_path, PathBuf, usage_error, safe_name, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, read_active_profile, install_storefront_package, print_json_report};

pub(in crate::cli) fn handle_storefront_install_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut source: Option<PathBuf> = None;
    let mut package_id: Option<String> = None;
    let mut profile: Option<String> = None;
    let mut no_profile = false;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--no-profile" => no_profile = true,
            "--profile" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--profile requires a name"));
                };
                profile = Some(safe_name(&value));
            }
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if source.is_none()
                {
                    source = Some(PathBuf::from(other));
                }
                else if package_id.is_none()
                {
                    package_id = Some(other.to_string());
                }
                else
                {
                    return Err(usage_error(
                        "storefront install takes a source directory and one package id",
                    ));
                }
            }
        }
    }
    let source = source.ok_or_else(|| {
        usage_error("storefront install needs a source directory")
    })?;
    let package_id = package_id.ok_or_else(|| {
        usage_error("storefront install needs a package id")
    })?;
    let profile = if no_profile
    {
        None
    }
    else
    {
        Some(profile.unwrap_or_else(|| read_active_profile(&game_root)))
    };
    let report = install_storefront_package(
        &game_root,
        &source,
        &package_id,
        profile.as_deref(),
    )?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "installed {} from {}{}",
        report.package_id,
        report.path,
        report
            .profile
            .as_deref()
            .map(|profile| format!(" into profile `{profile}`"))
            .unwrap_or_default()
    );
    return Ok(());
}
