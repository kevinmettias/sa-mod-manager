//! `saves dump`: print a save file's blocks, as fields or hex.

use super::{AppError, GAME_FLAG, PathBuf, game_flag_value, usage_error, read_save, print_json_report, dump_save};

pub(in crate::cli) fn handle_save_dump_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut game: Option<PathBuf> = None;
    let mut block: Option<usize> = None;
    let mut json = false;
    let mut hex = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--hex" => hex = true,
            GAME_FLAG => game = Some(game_flag_value(iter.next())?),
            "--block" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves dump --block requires a block number"));
                };
                let number = value.parse::<usize>().map_err(|err| {
                    usage_error(&format!("saves dump --block requires a number: {err}"))
                })?;
                block = Some(number);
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
                    return Err(usage_error("saves dump takes one save file"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("saves dump needs a save file"))?;
    if let Some(number) = block
    {
        let save = read_save(&path, game.as_deref())?;
        let Some(entry) = save.blocks.get(number) else {
            return Err(usage_error(&format!(
                "the save has no block {number}; the table has {} blocks",
                save.blocks.len()
            )));
        };
        if json
        {
            print_json_report(entry)?;
            return Ok(());
        }
        println!(
            "block {} {}: payload {:#x}, {} byte(s)",
            entry.number, entry.name, entry.payload_offset, entry.length
        );
        if hex
        {
            let payload = save.payload(number);
            for (row, chunk) in payload.chunks(32).enumerate()
            {
                let offset = row.saturating_mul(32);
                let cells: Vec<String> = chunk.iter().map(|byte| format!("{byte:02x}")).collect();
                println!("  {offset:06x}  {}", cells.join(" "));
            }
        }
        return Ok(());
    }
    let dump = dump_save(&path, game.as_deref())?;
    if json
    {
        print_json_report(&dump)?;
        return Ok(());
    }
    println!("save: {}", path.display());
    println!(
        "size: {} byte(s), checksum: {}",
        dump.size,
        if dump.checksum_ok { "ok" } else { "mismatch" }
    );
    if let Some(header) = &dump.header
    {
        println!(
            "version: {:#010x} ({}), name: {}",
            header.version, header.version_bytes, header.save_name
        );
        println!(
            "clock: month {} day {} {:02}:{:02}, weather {}",
            header.month, header.day, header.hour, header.minute, header.weather
        );
    }
    if let Some(info) = &dump.player_info
    {
        println!("money: ${}", info.money);
    }
    if let Some(script) = &dump.script
    {
        println!(
            "script: {} mission(s), {} thread(s), {} global(s)",
            script.mission_count, script.thread_count, script.global_count
        );
    }
    if let Some(stats) = &dump.stats
    {
        println!(
            "stats: {} float, {} int, last mission {}",
            stats.float_stats.len(),
            stats.int_stats.len(),
            stats.last_mission
        );
    }
    if let Some(tags) = &dump.tags
    {
        println!(
            "tags: {} total, {} fully painted, {} unpainted",
            tags.count, tags.fully_painted, tags.unpainted
        );
    }
    if let Some(jumps) = &dump.stunt_jumps
    {
        println!(
            "stunt jumps: {}/{} completed, {} found",
            jumps.completed.len(),
            jumps.count,
            jumps.found.len()
        );
    }
    println!("blocks:");
    for entry in &dump.blocks
    {
        println!(
            "  {:2} {:<24} payload {:#07x} length {:#06x}{}",
            entry.number,
            entry.name,
            entry.payload_offset,
            entry.length,
            if entry.gap_after.is_empty() { String::new() } else { format!(" ({} gap byte(s))", entry.gap_after.len()) }
        );
    }
    for note in &dump.notes
    {
        println!("  note: {note}");
    }
    return Ok(());
}
