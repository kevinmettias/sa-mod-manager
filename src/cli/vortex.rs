//! `vortex`: Vortex downloads and importing them.

use crate::prelude::{AppError, human_bytes, import_vortex_downloads, is_vortex_game_match, list_vortex_downloads, Path, PathBuf, vortex_game_for_root, vortex_status, VortexDownload, VortexImportOptions, VortexImportReport};
use super::{OutputMode, print_json_report, usage_error, default_game_root_path, GAME_FLAG, GAME_FLAG_REQUIRES_PATH};

/// Whether the Vortex listing includes site-extension archives.
#[derive(Clone, Copy)]
pub(super) enum ExtensionScope
{
    Include,
    GameOnly,
}

impl ExtensionScope
{
    pub(super) fn is_inclusive(self) -> bool
    {
        return matches!(self, ExtensionScope::Include);
    }
}

/// List Vortex downloads, optionally filtered to one game bucket.
pub(super) fn print_vortex_downloads(
    game_root: &Path,
    json: OutputMode,
    extensions: ExtensionScope,
    vortex_game: Option<String>,
) -> Result<(), AppError>
{
    let include_extensions = extensions.is_inclusive();
    let downloads = list_vortex_downloads(include_extensions)?;
    let wanted = vortex_game
        .clone()
        .or_else(|| vortex_game_for_root(game_root).map(str::to_string));
    let downloads: Vec<VortexDownload> = downloads
        .into_iter()
        .filter(|download| {
            wanted
                .as_deref()
                .is_none_or(|wanted| is_vortex_game_match(&download.game_id, wanted))
        })
        .collect();
    if json.is_json()
    {
        print_json_report(&downloads)?;
    }
    else
    {
        if downloads.is_empty()
        {
            println!("no Vortex downloads matched");
        }
        for download in downloads
        {
            let id = download
                .nexus_mod_id
                .map(|id| format!(" nexus:{id}"))
                .unwrap_or_default();
            println!(
                "{:<20} {:<58} {:>8}{id}",
                download.game_id,
                download.display_name,
                human_bytes(download.bytes)
            );
            println!("  {}", download.file_name);
        }
    }
    return Ok(());
}

pub(super) fn handle_vortex_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("vortex needs status, list or import"))?;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut vortex_game: Option<String> = None;
    let mut include_extensions = false;
    let mut dry_run = false;
    let mut fetch_metadata = true;
    let mut match_text: Option<String> = None;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--extensions" => include_extensions = true,
            "--dry-run" => dry_run = true,
            "--no-metadata" => fetch_metadata = false,
            "--vortex-game" =>
            {
                vortex_game =
                    Some(iter.next().ok_or_else(|| usage_error("--vortex-game needs an id"))?);
            }
            "--match" =>
            {
                match_text =
                    Some(iter.next().ok_or_else(|| usage_error("--match needs text"))?);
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
                return Err(usage_error(&format!(
                    "unexpected argument `{other}`; vortex takes status, list or import"
                )));
            }
        }
    }
    return match subcommand.as_str()
    {
        "status" =>
        {
            let status = vortex_status();
            if json
            {
                print_json_report(&status)?;
            }
            else
            {
                println!("Vortex data : {}", status.root);
                println!("downloads   : {}", status.downloads_root);
                println!("present     : {}", status.exists);
                println!("archives    : {}", status.downloads);
                for (game, count) in &status.by_game
                {
                    println!("  {game:<28} {count}");
                }
            }
            Ok(())
        }
        "list" => print_vortex_downloads(
            &game_root,
            OutputMode::from_json(json),
            if include_extensions
            {
                ExtensionScope::Include
            }
            else
            {
                ExtensionScope::GameOnly
            },
            vortex_game,
        ),

        "import" =>
        {
            let report = import_vortex_downloads(
                &game_root,
                &VortexImportOptions {
                    vortex_game,
                    include_extensions,
                    dry_run,
                    fetch_metadata,
                    match_text,
                },
            )?;
            if json
            {
                print_json_report(&report)?;
            }
            else
            {
                print_vortex_import(&report, if dry_run { " (dry run)" } else { "" });
            }
            Ok(())
        }
        other =>
        {
            Err(usage_error(&format!(
                "unknown vortex subcommand `{other}`; expected status, list or import"
            )))
        }
    };
}

/// Print a Vortex import report for humans.
pub(super) fn print_vortex_import(report: &VortexImportReport, suffix: &str)
{
    println!(
        "Vortex import: {} imported, {} skipped, {} failed{suffix}",
        report.imported, report.skipped, report.failed
    );
    for entry in &report.entries
    {
        println!("  [{}] {} — {}", entry.status, entry.game_id, entry.display_name);
        if let Some(error) = entry.error.as_deref()
        {
            println!("    {error}");
        }
    }
}
