
fn handle_backup_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut action = "list".to_string();
    let mut id: Option<String> = None;
    let mut game_root: Option<PathBuf> = None;
    let mut global = false;
    let mut json = false;
    let mut yes = false;
    let mut orphans = false;
    let mut reason = String::new();
    let mut keep: Option<usize> = None;
    let mut iter = arguments.into_iter();
    let mut first = true;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--global" => global = true,
            "--orphans" => orphans = true,
            "--json" => json = true,
            "--yes" => yes = true,
            "--reason" =>
            {
                reason = iter
                    .next()
                    .ok_or_else(|| usage_error("--reason needs text"))?;
            }
            "--keep" =>
            {
                keep = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--keep needs a number"))?
                        .parse::<usize>()
                        .map_err(|err| usage_error(&format!("--keep needs a positive number: {err}")))?,
                );
            }
            GAME_FLAG =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if first
                {
                    action = other.to_string();
                    first = false;
                }
                else if id.is_none()
                {
                    id = Some(other.to_string());
                }
                else
                {
                    return Err(usage_error("backup takes at most one snapshot id"));
                }
            }
        }
    }
    let root = game_root.unwrap_or_else(default_game_root_path);
    let scope = if global
    {
        BackupScope::Global
    }
    else
    {
        BackupScope::Game
    };
    let target = backup_target(scope, &root);
    return match action.as_str()
    {
        "create" => backup_create(BackupCommandRequest { target, json, id, reason, yes, keep, orphans }),

        "list" => backup_list(BackupCommandRequest { target, json, id, reason, yes, keep, orphans }),

        "verify" => backup_verify(BackupCommandRequest { target, json, id, reason, yes, keep, orphans }),

        "restore" => backup_restore(BackupCommandRequest { target, json, id, reason, yes, keep, orphans }),

        "prune" => backup_prune(BackupCommandRequest { target, json, id, reason, yes, keep, orphans }),

        _ => Err(usage_error(
            "backup supports `create`, `list`, `verify`, `restore` and `prune`",
        )),
    };
}

/// Which backup root this invocation targets.
enum BackupScope
{
    Global,
    Game,
}

/// Build the backup target for this invocation.
fn backup_target(scope: BackupScope, root: &Path) -> StateBackupTarget<'_>
{
    return match scope
    {
        BackupScope::Global => StateBackupTarget::Global,
        BackupScope::Game => StateBackupTarget::Game(root),
    };
}
