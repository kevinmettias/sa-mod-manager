//! `update detect`: find Nexus and GitHub update sources in a mod's readme.

use super::{AppError, default_game_root_path, GAME_FLAG, usage_error, GAME_FLAG_REQUIRES_PATH, PathBuf, detect_update_sources, DryRun, print_json_report};

pub(in crate::cli) fn handle_update_detect_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
    let mut all = false;
    let mut write = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--all" => all = true,
            "--write" => write = true,
            "--json" => json = true,
            GAME_FLAG =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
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
                if id.is_some()
                {
                    return Err(usage_error("update detect takes one mod id or --all"));
                }
                id = Some(other.to_string());
            }
        }
    }
    if id.is_some() && all
    {
        return Err(usage_error("update detect takes a mod id or --all, not both"));
    }
    if id.is_none() && !all
    {
        return Err(usage_error("update detect needs a mod id or --all"));
    }
    let report = detect_update_sources(
        &game_root,
        id.as_deref(),
        if write
        {
            DryRun::Apply
        }
        else
        {
            DryRun::Check
        },
    )?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    if report.candidates.is_empty()
    {
        println!("no Nexus or GitHub update-source candidates found");
    }
    for candidate in &report.candidates
    {
        println!(
            "{}: {} source from {}",
            candidate.mod_id, candidate.source.kind, candidate.evidence
        );
        if !write
        {
            println!(
                "  store it unconfirmed with `update detect {} --write`",
                candidate.mod_id
            );
        }
    }
    for line in &report.skipped
    {
        println!("skipped: {line}");
    }
    if write
    {
        println!(
            "stored {} unconfirmed source(s); confirm with `update confirm <id>`",
            report.written.len()
        );
    }
    else if !report.candidates.is_empty()
    {
        println!("nothing written; add --write to store the candidates");
    }
    return Ok(());
}
