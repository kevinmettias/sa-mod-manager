//! `asset inspect|extract|replace|verify|remove`: the entries of a game's archive.

use crate::prelude::{AppError, extract_archive_entry, human_bytes, inspect_archive, PathBuf, remove_archive_entry, replace_archive_entry, verify_archive};
use super::{GAME_FLAG, game_flag_value, usage_error, print_json_report};

pub(super) const MAX_LIST_LIMIT: usize = 50;

pub(super) fn handle_asset_command(arguments: Vec<String>) -> Result<(), AppError>
{
    if let Some(first) = arguments.first()
    {
        if first == "extract"
        {
            return handle_asset_extract_command(
                arguments.into_iter().skip(1).collect(),
            );
        }
        if first == "replace" || first == "add"
        {
            return handle_asset_replace_command(
                arguments.into_iter().skip(1).collect(),
            );
        }
        if first == "verify"
        {
            return handle_asset_verify_command(
                arguments.into_iter().skip(1).collect(),
            );
        }
        if first == "remove"
        {
            return handle_asset_remove_command(
                arguments.into_iter().skip(1).collect(),
            );
        }
    }
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("asset needs a subcommand; try `asset inspect <archive>`"))?;
    if subcommand != "inspect"
    {
        return Err(usage_error(&format!(
            "unknown asset subcommand `{subcommand}`; expected inspect"
        )));
    }
    let mut path: Option<PathBuf> = None;
    let mut game: Option<PathBuf> = None;
    let mut json = false;
    let mut limit = MAX_LIST_LIMIT;
    let mut filter: Option<String> = None;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => game = Some(game_flag_value(iter.next())?),
            "--limit" =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--limit needs a count"))?;
                limit = value
                    .parse::<usize>()
                    .map_err(|err| usage_error(&format!("--limit needs a non-negative integer: {err}")))?;
            }
            "--filter" =>
            {
                filter = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--filter needs text"))?,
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
                if path.is_some()
                {
                    return Err(usage_error("asset inspect takes one archive path"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("asset inspect needs an archive path"))?;
    let info = inspect_archive(&path, game.as_deref(), limit, filter.as_deref())?;
    if json
    {
        print_json_report(&info)?;
        return Ok(());
    }
    println!("archive: {}", info.file);
    println!(
        "size: {}; entries: {}; entry bytes: {}",
        human_bytes(info.file_bytes),
        info.entries,
        human_bytes(info.total_entry_bytes)
    );
    for problem in &info.problems
    {
        println!("problem: {problem}");
    }
    if let Some(filter) = &info.filter
    {
        println!(
            "filter: {filter} ({} match(es), {} shown)",
            info.matched, info.listed
        );
    }
    for entry in &info.sample
    {
        println!(
            "  {:<24} at {:>12} {}{}",
            entry.name,
            entry.offset,
            human_bytes(entry.bytes),
            if entry.packed { " [packed]" } else { "" }
        );
    }
    return Ok(());
}

pub(super) fn handle_asset_extract_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut game: Option<PathBuf> = None;
    let mut entry: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => game = Some(game_flag_value(iter.next())?),
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("asset extract --output requires a path"));
                };
                output = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_none()
                {
                    path = Some(PathBuf::from(other));
                }
                else if entry.is_none()
                {
                    entry = Some(other.to_string());
                }
                else
                {
                    return Err(usage_error(
                        "asset extract takes an archive path and one entry name",
                    ));
                }
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("asset extract needs an archive path"))?;
    let entry = entry.ok_or_else(|| usage_error("asset extract needs an entry name"))?;
    let output =
        output.ok_or_else(|| usage_error("asset extract needs --output <new-file>"))?;
    let report = extract_archive_entry(&path, game.as_deref(), &entry, &output)?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "extracted {} from {} to {} ({} bytes, {})",
        report.entry,
        report.source,
        report.output,
        report.bytes,
        report.sha256
    );
    return Ok(());
}

pub(super) fn handle_asset_replace_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut game: Option<PathBuf> = None;
    let mut entry: Option<String> = None;
    let mut payload: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => game = Some(game_flag_value(iter.next())?),
            "--payload" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("asset replace --payload requires a path"));
                };
                payload = Some(PathBuf::from(value));
            }
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("asset replace --output requires a path"));
                };
                output = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_none()
                {
                    path = Some(PathBuf::from(other));
                }
                else if entry.is_none()
                {
                    entry = Some(other.to_string());
                }
                else
                {
                    return Err(usage_error(
                        "asset replace takes an archive path and one entry name",
                    ));
                }
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("asset replace needs an archive path"))?;
    let entry = entry.ok_or_else(|| usage_error("asset replace needs an entry name"))?;
    let payload =
        payload.ok_or_else(|| usage_error("asset replace needs --payload <file>"))?;
    let output =
        output.ok_or_else(|| usage_error("asset replace needs --output <new-file>"))?;
    let report = replace_archive_entry(&path, game.as_deref(), &entry, &payload, &output)?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "{} {} in a derived archive: {} -> {}",
        if report.replaced { "replaced" } else { "added" },
        report.entry,
        report.source,
        report.output
    );
    println!(
        "entries: {}; payload: {} bytes, {}",
        report.entries,
        report.payload_bytes,
        report.payload_sha256
    );
    return Ok(());
}

pub(super) fn handle_asset_verify_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut game: Option<PathBuf> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => game = Some(game_flag_value(iter.next())?),
            other if other.starts_with('-') =>
            {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_some()
                {
                    return Err(usage_error("asset verify takes one archive path"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("asset verify needs an archive path"))?;
    let report = verify_archive(&path, game.as_deref())?;
    if json
    {
        print_json_report(&report)?;
        if !report.valid
        {
            return Err(AppError::Usage(format!(
                "{} is not a sound archive",
                report.file
            )));
        }
        return Ok(());
    }
    println!(
        "archive: {} ({} entries, {} bytes) — {}",
        report.file,
        report.entries,
        report.file_bytes,
        if report.valid { "valid" } else { "invalid" }
    );
    for problem in &report.problems
    {
        println!("  {problem}");
    }
    if !report.valid
    {
        return Err(AppError::Usage(format!(
            "{} is not a sound archive",
            report.file
        )));
    }
    return Ok(());
}

pub(super) fn handle_asset_remove_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut game: Option<PathBuf> = None;
    let mut entry: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => game = Some(game_flag_value(iter.next())?),
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("asset remove --output requires a path"));
                };
                output = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_none()
                {
                    path = Some(PathBuf::from(other));
                }
                else if entry.is_none()
                {
                    entry = Some(other.to_string());
                }
                else
                {
                    return Err(usage_error(
                        "asset remove takes an archive path and one entry name",
                    ));
                }
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("asset remove needs an archive path"))?;
    let entry = entry.ok_or_else(|| usage_error("asset remove needs an entry name"))?;
    let output =
        output.ok_or_else(|| usage_error("asset remove needs --output <new-file>"))?;
    let report = remove_archive_entry(&path, game.as_deref(), &entry, &output)?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "removed {} into a derived archive: {} -> {} ({} entries remain)",
        report.entry, report.source, report.output, report.entries
    );
    return Ok(());
}
