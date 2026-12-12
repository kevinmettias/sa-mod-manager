
fn handle_trash_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .unwrap_or_else(|| "list".to_string());
    let mut restore_batch: Option<String> = None;
    let mut force = false;
    let mut yes = false;
    let mut days: Option<u64> = None;
    let mut json = false;
    let mut game_root = default_game_root_path();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--force" => force = true,
            "--yes" => yes = true,
            "--json" => json = true,
            "--days" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--days requires a number"))?;
                days = Some(
                    value
                        .parse::<u64>()
                        .map_err(|err| usage_error(&format!("--days requires a number: {err}")))?,
                );
            }
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => {
                if restore_batch.is_some()
                {
                    return Err(usage_error("trash restore takes one batch name"));
                }
                restore_batch = Some(other.to_string());
            }
        }
    }
    return match subcommand.as_str()
    {
        "list" => print_trash_list(&game_root, OutputMode::from_json(json)),
        "restore" => restore_trash_command(&game_root, restore_batch, ForceMode::from_force(force)),
        "empty" => empty_trash_command(&game_root, days, Confirmation::from_yes(yes)),
        other => Err(usage_error(&format!(
            "unknown trash subcommand `{other}`; expected list, restore, or empty"
        ))),
    };
}
