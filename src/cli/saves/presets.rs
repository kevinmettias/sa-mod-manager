//! `saves preset`: list the built-in save presets or apply one to a save.

use crate::prelude::{AppError, edit_save, PathBuf, preset_edits, read_save, SaveCodec};
use super::{GAME_FLAG, game_flag_value, usage_error, print_json_report};

pub(super) fn handle_save_preset_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut game: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut backup_dir: Option<PathBuf> = None;
    let mut list = false;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--list" => list = true,
            GAME_FLAG => game = Some(game_flag_value(iter.next())?),
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves preset --output requires a path"));
                };
                output = Some(PathBuf::from(value));
            }
            "--backup-dir" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves preset --backup-dir requires a path"));
                };
                backup_dir = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => paths.push(PathBuf::from(other)),
        }
    }
    if list
    {
        let presets = SaveCodec::for_game(game.as_deref())?.presets()?;
        if json
        {
            print_json_report(&serde_json::json!(presets))?;
            return Ok(());
        }
        for preset in presets
        {
            println!("{:<24} {}", preset.name, preset.description);
        }
        return Ok(());
    }
    if paths.len() != 2
    {
        return Err(usage_error(
            "saves preset needs a save file and a preset name (or --list)",
        ));
    }
    let (path, name) = match paths.as_slice()
    {
        [path, name] => (
            path.clone(),
            name.to_string_lossy().trim_start_matches("--").to_string(),
        ),
        _ => return Err(usage_error("saves preset needs a save file and a preset name")),
    };
    let save = read_save(&path, game.as_deref())?;
    let edits = preset_edits(&save, &name)?;
    let report =
        edit_save(&save.codec, save.opened(&path), output.as_deref(), backup_dir.as_deref(), &edits)?;
    if json
    {
        print_json_report(&serde_json::json!({
            "preset": name,
            "report": report,
        }))?;
        return Ok(());
    }
    println!("preset: {name}");
    println!("source: {} ({})", report.source, report.source_sha256);
    println!("output: {} ({})", report.output, report.output_sha256);
    if let Some(backup) = &report.backup
    {
        println!("backup: {backup}");
    }
    for change in &report.changes
    {
        println!("  {}: {} -> {}", change.address, change.old, change.new);
    }
    println!("checksum: {}", if report.checksum_ok { "ok" } else { "mismatch" });
    return Ok(());
}
