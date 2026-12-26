//! `asset inspect|extract|replace|verify|remove`: GTA SA VER2 IMG archive entries.

use crate::prelude::{AppError, extract_img_entry, human_bytes, inspect_img_archive, PathBuf, remove_img_entry, replace_img_entry, verify_img_archive};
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
        .ok_or_else(|| usage_error("asset needs a subcommand; try `asset inspect <img>`"))?;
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
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_some()
                {
                    return Err(usage_error("asset inspect takes one IMG path"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("asset inspect needs an IMG path"))?;
    let info = inspect_img_archive(&path, game.as_deref(), limit, filter.as_deref())?;
    if json
    {
        print_json_report(&info)?;
        return Ok(());
    }
    println!("IMG: {}", info.file);
    println!(
        "size: {}; entries: {}; entry bytes: {}; out of bounds: {}",
        human_bytes(info.file_bytes),
        info.entries,
        human_bytes(info.total_entry_bytes),
        info.out_of_bounds
    );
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
            "  {:<24} sector {:>8} {:>5} sector(s) {}{}",
            entry.name,
            entry.offset_sectors,
            entry.streaming_sectors,
            human_bytes(entry.bytes),
            if entry.out_of_bounds {
                " [out of bounds]"
            } else {
                ""
            }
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
                return Err(AppError::Usage(format!(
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
                        "asset extract takes an IMG path and one entry name",
                    ));
                }
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("asset extract needs an IMG path"))?;
    let entry = entry.ok_or_else(|| usage_error("asset extract needs an entry name"))?;
    let output =
        output.ok_or_else(|| usage_error("asset extract needs --output <new-file>"))?;
    let report = extract_img_entry(&path, game.as_deref(), &entry, &output)?;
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
                return Err(AppError::Usage(format!(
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
                        "asset replace takes an IMG path and one entry name",
                    ));
                }
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("asset replace needs an IMG path"))?;
    let entry = entry.ok_or_else(|| usage_error("asset replace needs an entry name"))?;
    let payload =
        payload.ok_or_else(|| usage_error("asset replace needs --payload <file>"))?;
    let output =
        output.ok_or_else(|| usage_error("asset replace needs --output <new-file>"))?;
    let report = replace_img_entry(&path, game.as_deref(), &entry, &payload, &output)?;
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
        "entries: {}; payload: {} bytes in {} sector(s), {}",
        report.entries,
        report.payload_bytes,
        report.sectors,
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
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_some()
                {
                    return Err(usage_error("asset verify takes one IMG path"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("asset verify needs an IMG path"))?;
    let report = verify_img_archive(&path, game.as_deref())?;
    if json
    {
        print_json_report(&report)?;
        if !report.valid
        {
            return Err(AppError::Usage(format!(
                "IMG {} failed structural verification",
                report.file
            )));
        }
        return Ok(());
    }
    println!(
        "IMG: {} ({} entries, {} bytes) — {}",
        report.file,
        report.entries,
        report.file_bytes,
        if report.valid { "valid" } else { "invalid" }
    );
    for item in &report.out_of_bounds
    {
        println!("  out of bounds: {item}");
    }
    for index in &report.empty_names
    {
        println!("  empty name: entry {index}");
    }
    for item in &report.duplicate_names
    {
        println!("  duplicate name: {item}");
    }
    for item in &report.overlaps
    {
        println!("  overlap: {item}");
    }
    for note in &report.notes
    {
        println!("  {note}");
    }
    if !report.valid
    {
        return Err(AppError::Usage(format!(
            "IMG {} failed structural verification",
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
                return Err(AppError::Usage(format!(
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
                        "asset remove takes an IMG path and one entry name",
                    ));
                }
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("asset remove needs an IMG path"))?;
    let entry = entry.ok_or_else(|| usage_error("asset remove needs an entry name"))?;
    let output =
        output.ok_or_else(|| usage_error("asset remove needs --output <new-file>"))?;
    let report = remove_img_entry(&path, game.as_deref(), &entry, &output)?;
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
