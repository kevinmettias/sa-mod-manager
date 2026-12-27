//! `package browse`: imported packages with release, source and profile membership.

use crate::prelude::{AppError, browse_packages, PathBuf};
use super::{usage_error, default_game_root_path, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, print_json_report};

pub(super) fn handle_package_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("package needs a subcommand; try `package browse`"))?;
    if subcommand != "browse"
    {
        return Err(usage_error(&format!(
            "unknown package subcommand `{subcommand}`; expected browse"
        )));
    }
    let mut game_root = default_game_root_path();
    let mut query: Option<String> = None;
    let mut json = false;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--query" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--query requires text"));
                };
                query = Some(value);
            }
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = PathBuf::from(value);
            }
            other =>
            {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let report = browse_packages(&game_root, query.as_deref())?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "packages: {} of {} imported{}",
        report.matched,
        report.available,
        report
            .query
            .as_deref()
            .map(|query| format!(" matching `{query}`"))
            .unwrap_or_default()
    );
    for entry in &report.entries
    {
        println!(
            "  {:<28} {:<12} {}{}",
            entry.id,
            entry.release_version.as_deref().unwrap_or("-"),
            entry
                .source
                .as_ref()
                .map(|source| format!(
                    "{} {}{}",
                    source.kind,
                    if source.confirmed { "" } else { "(unconfirmed) " },
                    source.page_url.as_deref().unwrap_or("")
                ))
                .unwrap_or_else(|| "no source".to_string()),
            entry
                .update
                .as_ref()
                .map(|update| format!(
                    " — update {} ({})",
                    update.latest_version, update.status
                ))
                .unwrap_or_default()
        );
        if !entry.profiles.is_empty()
        {
            println!("    profiles: {}", entry.profiles.join(", "));
        }
    }
    return Ok(());
}
