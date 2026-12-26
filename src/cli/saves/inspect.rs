//! `saves inspect`: read-only GTA SA save metadata (size, checksum, version, name, money, missions).

use crate::prelude::fs;
use super::layout::{SaveCommandRoute, print_layout, resolve_save_command_route};
use super::{AppError, GAME_FLAG, PathBuf, game_flag_value, usage_error, inspect_save_file, print_json_report};

pub(in crate::cli) fn handle_save_inspect_command(arguments: Vec<String>) -> Result<(), AppError>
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
                    return Err(usage_error("saves inspect takes one save file"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("saves inspect needs a save file"))?;
    let bytes = fs::read(&path)
        .map_err(|err| AppError::Usage(format!("read save file {}: {err}", path.display())))?;
    if let SaveCommandRoute::Interpreter(route) = resolve_save_command_route(&path, &bytes, game.as_deref())?
    {
        let annotated = route.interpret(&bytes)?;
        if json
        {
            print_json_report(&annotated)?;
            return Ok(());
        }
        print_layout(&annotated, &route.item_fields(&annotated)?, &path);
        return Ok(());
    }
    let info = inspect_save_file(&path, game.as_deref())?;
    if json
    {
        print_json_report(&info)?;
        return Ok(());
    }
    println!("save: {}", info.file);
    if let Some(slot) = info.slot
    {
        println!("slot: {slot}");
    }
    if let Some(name) = &info.save_name
    {
        if !name.is_empty()
        {
            println!("name: {name}");
        }
    }
    println!(
        "size: {} byte(s), checksum: {}",
        info.bytes,
        if info.checksum_ok { "ok" } else { "mismatch" }
    );
    println!("version: {:#010x}", info.version);
    if let Some(money) = info.money
    {
        println!("money: ${money}");
    }
    if let Some(missions) = info.mission_count
    {
        println!("missions: {missions}");
    }
    if let Some(address) = info.on_mission_address
    {
        println!("on-mission variable address: {address:#010x}");
    }
    for note in &info.confidence
    {
        println!("  {note}");
    }
    return Ok(());
}
