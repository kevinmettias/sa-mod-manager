
fn handle_save_session_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("saves session needs a subcommand"))?;
    let mut game_root = default_game_root_path();
    let mut json = false;
    let mut save_set: Option<String> = None;
    let mut revision: Option<String> = None;
    let mut profile: Option<String> = None;
    let mut backend = "environment".to_string();
    let mut session_id: Option<String> = None;
    let mut save_roots: Vec<PathBuf> = Vec::new();
    let mut accept_live = false;
    let mut allow_cloud = false;
    let mut keep_live = false;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--accept-live" => accept_live = true,
            "--allow-cloud" => allow_cloud = true,
            "--keep-live" => keep_live = true,
            "--set" => {
                save_set = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--set needs a save-set name"))?,
                );
            }
            "--revision" => {
                revision = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--revision needs an id"))?,
                );
            }
            "--session" => {
                session_id = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--session needs an id"))?,
                );
            }
            "--backend" => {
                backend = iter
                    .next()
                    .ok_or_else(|| usage_error("--backend needs a name"))?;
            }
            "--save-root" => {
                save_roots.push(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--save-root needs a path"))?,
                ));
            }
            GAME_FLAG => {
                game_root = PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            PROFILE_FLAG => {
                profile = Some(safe_name(
                    &iter
                        .next()
                        .ok_or_else(|| usage_error(PROFILE_FLAG_REQUIRES_NAME))?,
                ));
            }
            other => {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    return match subcommand.as_str()
    {
        "begin" => save_session_begin(SaveSessionCommandOptions { save_set, revision, profile, session_id, save_roots, game_root, json, backend, accept_live, allow_cloud, keep_live }),

        "end" => save_session_end(SaveSessionCommandOptions { save_set, revision, profile, session_id, save_roots, game_root, json, backend, accept_live, allow_cloud, keep_live }),

        "recover" => save_session_recover(SaveSessionCommandOptions { save_set, revision, profile, session_id, save_roots, game_root, json, backend, accept_live, allow_cloud, keep_live }),

        "list" => save_session_list(SaveSessionCommandOptions { save_set, revision, profile, session_id, save_roots, game_root, json, backend, accept_live, allow_cloud, keep_live }),

        other => Err(usage_error(&format!(
            "unknown saves session subcommand `{other}`; expected begin, end, recover, or list"
        ))),
    };
}

/// One `save_session list` invocation.
fn save_session_list(options: SaveSessionCommandOptions) -> Result<(), AppError>
{
    let _save_set = options.save_set;
    let _revision = options.revision;
    let _session_id = options.session_id;
    let game_root = options.game_root;
    let json = options.json;
    let _backend = options.backend;

            let sessions = list_sessions(&game_root);
            if json
            {
                print_json_report(&sessions)?;
                return Ok(());
            }
            if sessions.is_empty()
            {
                println!("(no save sessions)");
            }
            for session in sessions
            {
                println!(
                    "{} {} set={} revision={} state={}{}{}",
                    session.session_id,
                    session.backend,
                    session.save_set,
                    session.revision,
                    session.state,
                    session
                        .game.exit_code
                        .map(|code| format!(" exit={code}"))
                        .unwrap_or_default(),
                    session
                        .result_diff
                        .as_ref()
                        .map(|diff| format!(
                            " +{} ~{} -{} save file(s)",
                            diff.added, diff.changed, diff.removed
                        ))
                        .unwrap_or_default()
                );
            }
            return Ok(());

}

fn print_saves_discovery(policy: &ResolvedSavePolicy) -> Result<(), AppError>
{
    let root = discover_save_root_for_adapter(policy.adapter, policy.save_root.as_deref())?;
    println!("save root: {}", root.display());
    let saves = scan_saves_for_adapter(&root, policy.adapter)?;
    if saves.is_empty()
    {
        println!("(no GTASAsf*.b saves)");
        return Ok(());
    }
    for save in saves
    {
        println!(
            "  {} slot={} {} bytes mtime={}",
            save.name,
            save.slot
                .map(|slot| slot.to_string())
                .unwrap_or_else(|| "?".to_string()),
            save.size,
            save.mtime_unix
        );
    }
    return Ok(());
}

fn print_saves_history(game_root: &Path) -> Result<(), AppError>
{
    let records = save_history(game_root);
    // Restores are their own append-only log; showing them with the snapshots
    // makes a restore (and the safety snapshot taken before it) auditable.
    let restores = restore_history(game_root);
    if records.is_empty() && restores.is_empty()
    {
        println!("(no save provenance recorded)");
        return Ok(());
    }
    let pruned = records
        .iter()
        .filter(|record| record.get("available") == Some(&serde_json::Value::Bool(false)))
        .count();
    for record in records
    {
        let text = serde_json::to_string_pretty(&record)
            .map_err(|err| AppError::Tool(format!("serialize save history: {err}")))?;
        println!("{text}");
    }
    for record in restores
    {
        let text = serde_json::to_string_pretty(&record)
            .map_err(|err| AppError::Tool(format!("serialize save history: {err}")))?;
        println!("{text}");
    }
    print_pruned_snapshot_note(pruned);
    return Ok(());
}

fn handle_last_run_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut game_root = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = Some(PathBuf::from(value));
            }
            other => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
        }
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    if json
    {
        let report = collect_doctor_report(&game_root)?;
        let value = serde_json::json!({
            "journal": report.latest_journal,
            "outcome": report.last_run,
            "environment_root": report.environment_root,
            "environment_session": report.latest_session,
        });
        let text = serde_json::to_string_pretty(&value)
            .map_err(|err| AppError::Tool(format!("serialize last run: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    return print_last_run(&game_root);
}

/// The parsed options one `backup` subcommand runs on.
struct BackupCommandRequest<'a>
{
    target: StateBackupTarget<'a>,
    json: bool,
    id: Option<String>,
    reason: String,
    yes: bool,
    keep: Option<usize>,
    orphans: bool,
}

/// One `backup create` invocation.
fn backup_create(options: BackupCommandRequest<'_>) -> Result<(), AppError>
{
    let json = options.json;
    let _id = options.id;
    let reason = options.reason;
    let target = options.target;

            let reason = if reason.trim().is_empty()
            {
                "manual"
            }
            else
            {
                reason.as_str()
            };
            let entry = create_state_backup(target, reason, "manual")?;
            if json
            {
                print_json_report(&entry)?;
                return Ok(());
            }
            println!(
                "backup {}: {} file(s), {} byte(s), {}",
                entry.id, entry.files, entry.bytes, entry.reason
            );
            return Ok(());

}

/// One `backup list` invocation.
fn backup_list(options: BackupCommandRequest<'_>) -> Result<(), AppError>
{
    let json = options.json;
    let id = options.id;
    let _reason = options.reason;
    let target = options.target;

            if id.is_some()
            {
                return Err(usage_error("backup list takes no snapshot id"));
            }
            let entries = list_state_backups(target)?;
            if json
            {
                print_json_report(&entries)?;
                return Ok(());
            }
            if entries.is_empty()
            {
                println!("no state backups");
                return Ok(());
            }
            for entry in entries
            {
                println!(
                    "{}  {}  {} file(s), {} byte(s)  {}",
                    entry.id,
                    if entry.in_progress { "INCOMPLETE" } else { "ok" },
                    entry.files,
                    entry.bytes,
                    entry.reason
                );
                if let Some(error) = entry.error
                {
                    println!("  error: {error}");
                }
            }
            return Ok(());

}

/// One `backup verify` invocation.
fn backup_verify(options: BackupCommandRequest<'_>) -> Result<(), AppError>
{
    let json = options.json;
    let id = options.id;
    let target = options.target;

            let id = id.ok_or_else(|| usage_error("backup verify needs a snapshot id"))?;
            let report = verify_state_backup(target, &id)?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            println!(
                "backup {id}: {}{}",
                if report.ok { "ok" } else { "DAMAGED" },
                if report.in_progress { " (interrupted)" } else { "" }
            );
            for path in report.missing
            {
                println!("  missing: {path}");
            }
            for path in report.corrupt
            {
                println!("  corrupt: {path}");
            }
            return Ok(());

}

/// One `backup restore` invocation.
fn backup_restore(options: BackupCommandRequest<'_>) -> Result<(), AppError>
{
    let json = options.json;
    let id = options.id;
    let yes = options.yes;
    let target = options.target;

            let id = id.ok_or_else(|| usage_error("backup restore needs a snapshot id"))?;
            if !yes
            {
                return Err(usage_error(
                    "backup restore replaces manager state; re-run with --yes",
                ));
            }
            let report = restore_state_backup(target, &id)?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            println!(
                "restored {} file(s), removed {}{}; pre-restore backup {}",
                report.restored,
                report.removed,
                if report.removed == 1 { " file" } else { " files" },
                report.pre_restore
            );
            return Ok(());

}

/// One `backup prune` invocation.
fn backup_prune(options: BackupCommandRequest<'_>) -> Result<(), AppError>
{
    let json = options.json;
    let yes = options.yes;
    let keep = options.keep;
    let orphans = options.orphans;
    let target = options.target;

            if !yes
            {
                return Err(usage_error("backup prune moves old snapshots to trash; re-run with --yes"));
            }
            if orphans
            {
                let moved = prune_orphan_state_backups()?;
                if json
                {
                    print_json_report(&serde_json::json!({"orphan_stores_moved": moved}))?;
                    return Ok(());
                }
                println!("moved {moved} orphaned backup store(s) to backup trash");
                return Ok(());
            }
            let keep = keep.unwrap_or_else(crate::settings::state_backup_keep);
            let moved = prune_state_backups(target, keep)?;
            if json
            {
                print_state_prune_json(moved, keep)?;
                return Ok(());
            }
            print_state_prune_text(moved, keep);
            return Ok(());

}

/// Print the prune result as JSON.
fn print_state_prune_json(moved: usize, keep: usize) -> Result<(), AppError>
{
    print_json_report(&serde_json::json!({"moved": moved, "keep": keep}))?;
    return Ok(());
}

/// Print the prune result for a human reader.
fn print_state_prune_text(moved: usize, keep: usize)
{
    println!("pruned {moved} state backup(s), keeping {keep}");
}
