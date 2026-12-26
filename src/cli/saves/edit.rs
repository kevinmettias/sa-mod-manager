//! `saves edit`: write a checksum-recalculated derived GTA SA save; the original is never modified.

use super::{AppError, GAME_FLAG, PathBuf, game_flag_value, usage_error, open_save_document, print_json_report};

pub(in crate::cli) fn handle_save_edit_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut game: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut name: Option<String> = None;
    let mut money: Option<i64> = None;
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
                    return Err(usage_error("saves edit --output requires a path"));
                };
                output = Some(PathBuf::from(value));
            }
            "--name" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves edit --name requires a value"));
                };
                name = Some(value);
            }
            "--money" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves edit --money requires a value"));
                };
                money = Some(value.parse::<i64>().map_err(|err| {
                    usage_error(&format!("saves edit --money requires an integer: {err}"))
                })?);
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
                    return Err(usage_error("saves edit takes one save file"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("saves edit needs a save file"))?;
    let output = output.ok_or_else(|| {
        usage_error(
            "saves edit needs --output <new-file>; the original save is never modified",
        )
    })?;
    if name.is_none() && money.is_none()
    {
        return Err(usage_error("saves edit needs --name and/or --money"));
    }
    let mut document = open_save_document(&path, game.as_deref())?;
    if let Some(name) = name.as_deref()
    {
        document.set_name(name)?;
    }
    if let Some(money) = money
    {
        document.set_money(money)?;
    }
    let report = document.write_derived(&output)?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("source: {} ({})", report.source, report.source_sha256);
    println!("derived: {} ({})", report.output, report.output_sha256);
    for change in &report.changes
    {
        println!("  {change}");
    }
    return Ok(());
}
