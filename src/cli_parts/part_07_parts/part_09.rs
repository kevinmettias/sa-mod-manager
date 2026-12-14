
fn run_managed_environment_launch(
    options: &EnvironmentLaunchOptions<'_>,
    set: &str,
    created_vault: Option<&str>,
) -> Result<(), AppError>
{
    let (roots, adapter, profile_name) =
        save_roots_for_command(options.game_root, Some(options.profile), options.save.roots)?;
    let sources = save_root_sources(&roots);
    if let Some(name) = created_vault
        && !options.json
    {
        println!("created and bound default save vault {name} from the live saves");
    }
    // Compatibility warnings are recorded in the session too; show them before
    // the game starts.
    let warnings = preflight_save_session(SessionPreflight {
        game_root: options.game_root,
        save_set: set,
        revision: None,
        roots: &sources,
        profile: Some(options.profile),
    })
    .map(|preflight| preflight.warnings)
    .unwrap_or_default();
    if !options.json
    {
        for warning in &warnings
        {
            println!("warning: {warning}");
        }
    }
    let outcome = run_managed_save_session(
        BeginSaveSession {
            game_root: options.game_root,
            save_set: set,
            revision: None,
            profile: &profile_name,
            adapter: adapter.as_deref(),
            backend: "environment",
            roots: &sources,
            accept_external: options.accept_live,
            allow_cloud: options.allow_cloud,
        },
        |session_id| {
            let report = launch_environment_with_pid_hook(
                options.game_root,
                options.profile,
                LaunchWait::Wait,
                |pid| record_session_game_pid(options.game_root, session_id, pid),
            )?;
            record_session_game_exit(options.game_root, session_id, report.exit_code.map(i64::from));
            Ok(report)
        },
    )?;
    let (report, ended) = match (outcome.run, outcome.ended)
    {
        (Ok(report), Ok(ended)) => (report, ended),
        (Ok(_), Err(err)) =>
        {
            return Err(AppError::Tool(format!(
                "the game exited but the save session could not be finalized: {err}"
            )));
        }
        (Err(err), Ok(ended)) =>
        {
            return Err(AppError::Tool(format!(
                "launch failed: {err}; the save session was captured as {} and the previous live saves restored",
                ended.captured_revision
            )));
        }
        (Err(err), Err(end_err)) =>
        {
            return Err(AppError::Tool(format!(
                "launch failed: {err}; the save session also failed to finalize: {end_err}"
            )));
        }
    };
    return print_managed_launch_report(options, &report, &ended, &warnings);
}

fn print_managed_launch_report(
    options: &EnvironmentLaunchOptions<'_>,
    report: &CowLaunchReport,
    ended: &SaveSessionEnd,
    warnings: &[String],
) -> Result<(), AppError>
{
    if options.json
    {
        let value = serde_json::json!({
            "launch": report,
            "save_set": ended.save_set,
            "captured_revision": ended.captured_revision,
            "live_restored": ended.live_restored,
            "restored_files": ended.restored_files,
            "save_diff": ended.save_diff,
            "warnings": warnings,
        });
        print_json_report(&value)?;
        return Ok(());
    }
    println!("environment: {}", report.environment_root);
    println!("pid: {}", report.pid);
    if let Some(code) = report.exit_code
    {
        println!("exit code: {code}");
    }
    println!("save set: {}", ended.save_set);
    println!("captured revision: {}", ended.captured_revision);
    if let Some(diff) = &ended.save_diff
    {
        println!(
            "save changes: +{} -{} ~{} ({} unchanged)",
            diff.added, diff.removed, diff.changed, diff.unchanged
        );
        if let (Some(before), Some(after)) = (&diff.from_save, &diff.to_save)
        {
            println!(
                "progress: money {} -> {}, missions {} -> {}",
                before.money.map(|money| format!("${money}")).unwrap_or_else(|| "?".to_string()),
                after.money.map(|money| format!("${money}")).unwrap_or_else(|| "?".to_string()),
                before.missions.map(|missions| missions.to_string()).unwrap_or_else(|| "?".to_string()),
                after.missions.map(|missions| missions.to_string()).unwrap_or_else(|| "?".to_string())
            );
        }
    }
    println!(
        "live saves: {}",
        if ended.live_restored { "restored" } else { "left materialized" }
    );
    return Ok(());
}

fn print_unmanaged_launch(
    options: &EnvironmentLaunchOptions<'_>,
    report: &CowLaunchReport,
) -> Result<(), AppError>
{
    if options.json
    {
        print_json_report(report)?;
        return Ok(());
    }
    println!("environment: {}", report.environment_root);
    println!("pid: {}", report.pid);
    if let Some(code) = report.exit_code
    {
        println!("exit code: {code}");
    }
    else
    {
        println!("detached");
    }
    return Ok(());
}
/// Whether a destructive command was explicitly confirmed with `--yes`.
#[derive(Clone, Copy)]
enum Confirmation
{
    Confirmed,
    Unconfirmed,
}

impl Confirmation
{
    fn from_yes(value: bool) -> Self
    {
        return if value { Confirmation::Confirmed } else { Confirmation::Unconfirmed };
    }

    fn is_confirmed(self) -> bool
    {
        return matches!(self, Confirmation::Confirmed);
    }
}

/// Move one environment to trash, reporting whether it existed.
fn delete_environment_command(
    game_root: &std::path::Path,
    profile: &str,
    json: OutputMode,
    confirmation: Confirmation,
) -> Result<(), AppError>
{
    if !confirmation.is_confirmed()
    {
        return Err(usage_error(
            "environment delete moves the environment to trash; re-run with --yes",
        ));
    }
    let removed = delete_environment(game_root, profile)?;
    if json.is_json()
    {
        let value = serde_json::json!({
            "profile": profile,
            "removed": removed,
        });
        print_json_report(&value)?;
        return Ok(());
    }
    println!(
        "environment {}: {}",
        if removed { "moved to trash" } else { "not built" },
        profile
    );
    return Ok(());
}

/// The parsed options one VFS subcommand runs on.
struct VfsCommandOptions
{
    vfs_save_set: Option<String>,
    profile: Option<String>,
    json: bool,
    accept_live: bool,
    allow_cloud: bool,
    verify: bool,
    allow_existing_writes: bool,
    shared: bool,
    game_root: PathBuf,
    /// Override the profile's preflight blockers, as `prepare-run --force` does.
    force: ForceMode,
}

/// One `vfs status` invocation.
fn vfs_status(options: VfsCommandOptions) -> Result<(), AppError>
{
    let profile = options.profile;
    let json = options.json;

            if profile.is_some()
            {
                return Err(usage_error("vfs status takes no profile"));
            }
            let status = vfs_provider_status();
            if json
            {
                print_json_report(&status)?;
                return Ok(());
            }
            println!("provider: {}", status.path);
            println!("available: {}", status.available);
            println!(
                "abi: {} (expected {})",
                status
                    .abi_version
                    .map(|version| version.to_string())
                    .unwrap_or_else(|| "unknown".to_string()),
                status.expected_abi
            );
            println!(
                "sha256: {}",
                status.sha256.as_deref().unwrap_or("(unknown)")
            );
            println!(
                "capabilities: mount={} launch={} write_isolation={}",
                status.mount_supported,
                status.launch_supported,
                status.write_isolation_supported
            );
            if let Some(reason) = &status.reason
            {
                println!("reason: {reason}");
            }
            println!(
                "the provider is optional; native and copy-on-write deployments remain available"
            );
            return Ok(());

}

/// One `vfs launch` invocation.
fn vfs_launch(options: VfsCommandOptions) -> Result<(), AppError>
{
    let vfs_save_set = options.vfs_save_set;
    let profile = options.profile;
    let json = options.json;
    let accept_live = options.accept_live;
    let allow_cloud = options.allow_cloud;
    let verify = options.verify;
    let allow_existing_writes = options.allow_existing_writes;
    let shared = options.shared;
    let game_root = options.game_root;

            let profile_name = profile
                .ok_or_else(|| usage_error("vfs launch needs a profile"))?;
            if shared && vfs_save_set.is_some()
            {
                return Err(usage_error(
                    "--shared cannot be combined with --save-set",
                ));
            }
            let report = launch_profile_via_vfs(
                &game_root,
                &profile_name,
                VfsLaunchOptions {
                    accept_live,
                    allow_cloud,
                    verify,
                    allow_existing_writes,
                    manage_saves: !shared,
                    save_set: vfs_save_set,
                    force: options.force,
                },
            )?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            println!("provider: {}", report.provider);
            println!("profile: {}", report.profile);
            println!("pid: {}", report.pid);
            println!("exit code: {}", report.exit_code);
            println!(
                "mounts: {} directory, {} file overlay(s)",
                report.directory_mounts, report.file_overlays
            );
            println!("overwrite: {}", report.overwrite_root);
            println!("provider log: {}", report.provider_log);
            println!(
                "write isolation: {}",
                report.write_isolation_supported
            );
            if let Some(revision) = &report.managed_save_revision
            {
                println!(
                    "save session: captured {revision}; live restored: {}",
                    report.live_restored.unwrap_or(false)
                );
            }
            for line in &report.drift
            {
                println!("drift: {line}");
            }
            for note in &report.notes
            {
                println!("note: {note}");
            }
            return Ok(());

}

/// One `vfs probe` invocation.
fn vfs_probe(options: VfsCommandOptions) -> Result<(), AppError>
{
    let profile = options.profile;
    let json = options.json;
    let game_root = options.game_root;

            if profile.is_some()
            {
                return Err(usage_error("vfs probe takes no profile"));
            }
            let report = probe_vfs_provider(&game_root)?;
            if json
            {
                print_json_report(&report)?;
            }
            else
            {
                println!("provider: {}", report.provider);
                println!("mount: {}", report.mount_ok);
                println!("pid: {}", report.launch_pid);
                println!("exit code: {}", report.exit_code);
                println!("virtual read: {}", report.virtual_read_ok);
                println!("virtual read (32-bit): {}", report.virtual_read_32bit);
                println!("write isolation: {}", report.write_isolation_ok);
                println!("provider log: {}", report.provider_log);
                if let Some(detail) = &report.detail
                {
                    println!("detail: {detail}");
                }
            }
            if !report.virtual_read_ok
            {
                return Err(AppError::Tool(
                    report
                        .detail
                        .unwrap_or_else(|| "the virtual file was not visible".to_string()),
                ));
            }
            return Ok(());

}

/// One `vfs plan` invocation.
fn vfs_plan(options: VfsCommandOptions) -> Result<(), AppError>
{
    let profile = options.profile;
    let json = options.json;
    let game_root = options.game_root;

            let profile_name = profile.unwrap_or_else(|| read_active_profile(&game_root));
            let plan = collect_vfs_mount_plan(&game_root, &profile_name)?;
            if json
            {
                print_json_report(&plan)?;
                return Ok(());
            }
            println!("profile: {}", plan.profile);
            println!(
                "mounts: {} directory, {} file",
                plan.mounts.len(),
                plan.files.len()
            );
            for mount in &plan.mounts
            {
                println!(
                    "  {} [{}]: {} -> {}",
                    mount.mod_id, mount.kind, mount.source, mount.target
                );
            }
            for file in &plan.files
            {
                println!(
                    "  {} [{} file]: {} -> {}",
                    file.mod_id, file.kind, file.source, file.target
                );
            }
            for note in &plan.notes
            {
                println!("note: {note}");
            }
            println!(
                "this is the overlay plan only; no provider mounted or launched anything"
            );
            return Ok(());

}
