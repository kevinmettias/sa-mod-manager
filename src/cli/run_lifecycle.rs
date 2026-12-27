//! `plan-run`, `prepare-run`, `cleanup-run`, `rollback` and `recover`: a managed run from plan to cleanup.

use crate::prelude::{acquire_run_lock, AppError, collect_run_plan_with_identity, DEFAULT_GC_KEEP, DryRun, human_bytes, log_info, log_warn, observe_saves_for_journal, online_launch_gate, PathBuf, PlanDetail, prepare_run, PrepareRunOptions, PrepareRunReport, profile_online_policy, read_active_profile, recover_interrupted_install, recover_save_sessions, resolve_save_policy, rollback_journal, rollback_journal_with_options, RollbackOptions, run_gc, safe_name, SaveBackupMode, SavePolicyOverrides, validate_rollback_plugins};
use super::{default_game_root_path, GAME_FLAG, usage_error, GAME_FLAG_REQUIRES_PATH, extract_flag_value_from_arguments, parse_game_root_from_arguments, ReportFormat, CliArguments, game_root_from_cli_arguments, optional_game_root_from_raw_arguments};

pub(super) const OVERWRITE_LIST_LIMIT: usize = 20;

pub(super) fn handle_plan_run_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut check_identical = false;
    let mut profile: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--check-identical" => check_identical = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::CommandLine(format!("unexpected argument `{other}`")));
            }
            other => {
                if profile.is_some()
                {
                    return Err(usage_error("plan-run takes at most one profile name"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let plan = collect_run_plan_with_identity(
        &game_root,
        &profile,
        PlanDetail {
            check_identical,
            include_runtime: false,
        },
    )?;
    if json
    {
        let text = serde_json::to_string_pretty(&plan)
            .map_err(|err| AppError::Tool(format!("serialize run plan: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("profile: {}", plan.profile);
    println!(
        "would copy: {} file(s), {} across {} root(s)",
        plan.files.total,
        human_bytes(plan.total_bytes),
        plan.roots.len()
    );
    if plan.files.skipped > 0 || plan.files.suppressed > 0
    {
        println!(
            "not copied: {} file(s) by skip_files pattern(s), {} by winner override(s)",
            plan.files.skipped, plan.files.suppressed
        );
    }
    if plan.files.runtime > 0 || plan.files.save > 0
    {
        println!(
            "not copied: {} runtime/bootstrap file(s) and {} save file(s) (a run never installs these; install the runtime layer explicitly)",
            plan.files.runtime, plan.files.save
        );
    }
    if plan.files.review_blocked > 0
    {
        println!(
            "not copied: {} file(s) from package(s) awaiting review; a run refuses this profile until they are approved (`--force` runs it without them)",
            plan.files.review_blocked
        );
    }
    if plan.files.already_present > 0
    {
        println!(
            "already in place: {} file(s) from adopted identity root(s)",
            plan.files.already_present
        );
    }
    if plan.files.identical > 0
    {
        println!(
            "already identical on disk: {} file(s) (a run skips them)",
            plan.files.identical
        );
    }
    if plan.files.existing > 0
    {
        println!(
            "replaces {} existing destination file(s); the run backs them up first",
            plan.files.existing
        );
    }
    if !plan.option_choices.is_empty()
    {
        println!(
            "option groups offered by mods (content is included only when chosen at import):"
        );
        for (mod_id, options) in &plan.option_choices
        {
            println!("  {mod_id}: {}", options.join(", "));
        }
    }
    for root in &plan.roots
    {
        println!(
            "  [{}] {} -> {} ({}): {} file(s), {}{}",
            root.load_order,
            root.source,
            root.target,
            root.kind,
            root.files,
            human_bytes(root.bytes),
            if root.source_exists { "" } else { " [MISSING SOURCE]" }
        );
    }
    if !plan.overwrites.is_empty()
    {
        println!("overwritten destinations (later load order wins):");
        for target in plan.overwrites.iter().take(OVERWRITE_LIST_LIMIT)
        {
            println!("  {target}");
        }
        let more = plan.overwrites.len().saturating_sub(OVERWRITE_LIST_LIMIT);
        if more > 0
        {
            println!("  ... and {more} more");
        }
    }
    if !plan.missing_sources.is_empty()
    {
        println!("missing sources:");
        for source in &plan.missing_sources
        {
            println!("  {source}");
        }
    }
    return Ok(());
}

pub(super) fn handle_prepare_run_command(mut arguments: Vec<String>) -> Result<(), AppError>
{
    // Profile is the first non-flag token; when omitted, use the active profile.
    // Materializing is the default; `--launch` opts into the managed run, which
    // waits for the game and rolls back automatically. `--no-modloader-profile`
    // keeps the files installed but skips the managed `-modprof` argument for
    // ModLoader versions/builds where it causes a launch failure.
    let mut save_overrides = SavePolicyOverrides::default();
    if let Some(value) = extract_flag_value_from_arguments(&mut arguments, "--save-root")
    {
        save_overrides.save_root = Some(PathBuf::from(value));
    }
    if let Some(value) = extract_flag_value_from_arguments(&mut arguments, "--save-backup")
    {
        save_overrides.mode = Some(
            SaveBackupMode::from_name(&value)
                .ok_or_else(|| usage_error("--save-backup requires off|snapshot|prompt"))?,
        );
    }
    if let Some(value) = extract_flag_value_from_arguments(&mut arguments, "--save-backup-dir")
    {
        save_overrides.backup_dir = Some(PathBuf::from(value));
    }
    if let Some(value) = extract_flag_value_from_arguments(&mut arguments, "--save-retention")
    {
        save_overrides.retention = Some(
            value
                .parse::<usize>()
                .map_err(|err| usage_error(&format!("--save-retention requires a positive integer: {err}")))?,
        );
    }
    let mut profile = None;
    let mut launch = false;
    let mut writes_loader_profile = true;
    let mut activate = false;
    let mut force = false;
    let mut json = false;
    let mut rest = Vec::new();
    for arg in arguments
    {
        match arg.as_str()
        {
            "--launch" => launch = true,
            "--no-launch" => launch = false,
            // domain-vocabulary: allow: stable CLI flag name
            "--no-loader-profile" => writes_loader_profile = false,
            "--activate" => activate = true,
            "--no-activate" => activate = false,
            "--force" => force = true,
            "--json" => json = true,
            "--no-save-backup" => save_overrides.mode = Some(SaveBackupMode::Off),
            _ if profile.is_none() && !arg.starts_with("--") => profile = Some(arg),
            _ => rest.push(arg),
        }
    }
    let game_root = parse_game_root_from_arguments(rest, default_game_root_path())?;
    let profile_name = match profile {
        Some(profile) => safe_name(&profile),
        None => read_active_profile(&game_root),
    };
    let policy = resolve_save_policy(&game_root, &profile_name, &save_overrides);
    // A single-player profile refuses a managed launch the game cannot verify as
    // offline, before anything is materialized.
    let offline_launch_args = if launch
    {
        let online_policy = profile_online_policy(&game_root, &profile_name)?;
        online_launch_gate(&game_root, &profile_name, online_policy)?
    }
    else
    {
        Vec::new()
    };
    // The snapshot is taken inside the run, after preflight and the launch
    // target pass but before materializing or starting the game: a refused run
    // takes none, and `--launch` cannot race the game's own save writes.
    // prepare_run records the "prepared" deploy event itself, before a
    // launched run is rolled back.
    let report: PrepareRunReport = prepare_run(
        &game_root,
        &profile_name,
        PrepareRunOptions {
            launch,
            writes_loader_profile,
            activate,
            force,
            save_policy: Some(policy),
            offline_launch_args,
        },
    )?;
    let format = if json
    {
        ReportFormat::Json
    }
    else
    {
        ReportFormat::Human
    };
    print_prepare_run_report(&report, format)?;
    return Ok(());
}

/// Print the prepare-run report when the caller asked for JSON.
pub(super) fn print_prepare_run_report(report: &PrepareRunReport, format: ReportFormat) -> Result<(), AppError>
{
    if format == ReportFormat::Human
    {
        return Ok(());
    }
    let text = serde_json::to_string_pretty(report)
        .map_err(|err| AppError::Tool(format!("serialize prepare-run report: {err}")))?;
    println!("{text}");
    return Ok(());
}

pub(super) fn handle_cleanup_run_command(mut arguments: Vec<String>) -> Result<(), AppError>
{
    let keep_loader_config = arguments.iter().any(|argument| argument == "--keep-ini");
    arguments.retain(|argument| argument != "--keep-ini");
    let mut cursor = CliArguments::new(arguments);
    let journal = cursor.required("journal path")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let journal_path = PathBuf::from(journal);
    // Hold the run lock through cleanup so a concurrent prepare-run cannot start
    // while files/journal entries are being removed.
    let _run_lock = acquire_run_lock(&game_root)?;
    validate_rollback_plugins(&game_root, &journal_path, true, keep_loader_config)?;
    if let Err(err) = observe_saves_for_journal(&game_root, &journal_path)
    {
        log_warn!("could not record save provenance (continuing): {err}");
    }
    let result = rollback_journal_with_options(
        &journal_path,
        &game_root,
        RollbackOptions {
            keep_loader_config,
            ..RollbackOptions::for_cleanup(&journal_path)
        },
    );
    if result.is_ok()
    {
        // Successful cleanup is the safe point to prune old transaction state.
        match run_gc(&game_root, DEFAULT_GC_KEEP, DryRun::Apply)
        {
            Ok(report) if !report.is_empty() => log_info!("pruned old runs: {}", report.summary()),
            Ok(_) => {}
            Err(err) => log_warn!("could not prune old runs: {err}"),
        }
    }
    return result;
}

pub(super) fn handle_rollback_command(arguments: Vec<String>) -> Result<(), AppError>
{
    return rollback_from_arguments(arguments, "journal path");
}

pub(super) fn handle_recover_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let game_root = optional_game_root_from_raw_arguments(arguments)?;
    match recover_interrupted_install(&game_root)?
    {
        Some(txid) => println!("recovered interrupted install {txid}: game folder restored"),
        None => println!(
            "no interrupted install to recover under {}",
            game_root.display()
        ),
    }
    // Runs a session left applied (killed during its launch, or a cleanup
    // that failed). The shim's No mods choice recovers through here, so the
    // game starts from the folder as it was before them.
    {
        let _run_lock = acquire_run_lock(&game_root)?;
        for journal in crate::planning::recover_abandoned_runs(&game_root)?
        {
            println!("recovered run left applied: {}", journal.display());
        }
    }
    for report in recover_save_sessions(&game_root)?
    {
        if !report.finished
        {
            println!("save session {} was left open: {}", report.session_id, report.notes.join("; "));
            continue;
        }
        println!(
            "recovered save session {} (set {}, captured {}{})",
            report.session_id,
            report.save_set,
            report
                .recovered_revision
                .as_deref()
                .unwrap_or("no new revision"),
            if report.live_restored {
                ", live saves restored"
            } else {
                ""
            }
        );
        for note in report.notes
        {
            println!("  note: {note}");
        }
    }
    return Ok(());
}

pub(super) fn rollback_from_arguments(arguments: Vec<String>, label: &str) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let journal = cursor.required(label)?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let journal_path = PathBuf::from(journal);
    // Like `cleanup-run`: a live run or a prepare owns the game folder until
    // it releases the run lock.
    let _run_lock = acquire_run_lock(&game_root)?;
    validate_rollback_plugins(&game_root, &journal_path, false, false)?;
    return rollback_journal(&journal_path, &game_root);
}
