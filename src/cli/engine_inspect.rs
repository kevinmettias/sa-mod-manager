//! `engine inspect`: the game executable's capability report.

use crate::prelude::{AppError, inspect_engine, PathBuf};
use super::{usage_error, default_game_root_path, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, print_json_report};

pub(super) const BITS_64: u32 = 64;

pub(super) const BITS_32: u32 = 32;

pub(super) fn handle_engine_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("engine needs a subcommand; try `engine inspect`"))?;
    if subcommand != "inspect"
    {
        return Err(usage_error(&format!(
            "unknown engine subcommand `{subcommand}`; expected inspect"
        )));
    }
    let mut game_root = default_game_root_path();
    let mut json = false;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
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
    let report = inspect_engine(&game_root)?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "engine image: {} ({}, {} bit{})",
        report.image.path,
        report.image.machine,
        if report.image.is_64_bit { BITS_64 } else { BITS_32 },
        if report.image.large_address_aware {
            ", large-address-aware"
        } else {
            ""
        }
    );
    println!(
        "subsystem: {} {}; image base: {}; bytes: {}",
        report.image.subsystem,
        report.image.subsystem_version,
        report.image.image_base,
        report.image.bytes
    );
    if !report.renderer_files.is_empty()
    {
        println!("renderer files: {}", report.renderer_files.join(", "));
    }
    if !report.loader_files.is_empty()
    {
        println!("loader files: {}", report.loader_files.join(", "));
    }
    for note in &report.notes
    {
        println!("  {note}");
    }
    return Ok(());
}
