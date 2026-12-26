//! `environment launch`: validate the launch flags, decide the save set, and run a managed or unmanaged launch.

use super::{PathBuf, Path, AppError, state_directory, read_profile_json, profile_save_set, launch_environment, LaunchWait, usage_error, find_save_roots_for_launch, save_roots_for_command, set_profile_save_set, is_save_set_present, save_root_sources, ensure_environment_vault, create_save_set, NewSaveSetSource, preflight_save_session, SessionPreflight, run_managed_save_session, BeginSaveSession, launch_environment_with_pid_hook, record_session_game_pid, record_session_game_exit, CowLaunchReport, SaveSessionEnd, print_json_report};

/// The save-set side of an environment launch, kept together.
pub(in crate::cli) struct EnvironmentLaunchSaveSet<'a>
{
    pub(in crate::cli) explicit: Option<String>,
    pub(in crate::cli) new: Option<String>,
    pub(in crate::cli) revision: Option<String>,
    pub(in crate::cli) roots: &'a [PathBuf],
}

/// The launch flags `environment launch` parsed.
pub(in crate::cli) struct EnvironmentLaunchOptions<'a>
{
    pub(in crate::cli) game_root: &'a Path,
    pub(in crate::cli) profile: &'a str,
    pub(in crate::cli) json: bool,
    pub(in crate::cli) shared: bool,
    pub(in crate::cli) wait: bool,
    pub(in crate::cli) save: EnvironmentLaunchSaveSet<'a>,
    pub(in crate::cli) from_live: bool,
    pub(in crate::cli) from_empty: bool,
    pub(in crate::cli) from_set: Option<String>,

    pub(in crate::cli) accept_live: bool,
    pub(in crate::cli) allow_cloud: bool,
}

/// The save-set decision a launch made before starting.
pub(in crate::cli) struct LaunchSaveSet
{
    pub(in crate::cli) selected: Option<String>,
    pub(in crate::cli) created_vault: Option<String>,
    pub(in crate::cli) unmanaged_note: Option<String>,
}

pub(in crate::cli) fn launch_environment_command(options: EnvironmentLaunchOptions<'_>) -> Result<(), AppError>
{
    crate::logging::open_for_game_root(options.game_root);
    validate_environment_launch_flags(&options)?;
    let profile_path = state_directory(options.game_root)
        .join("profiles")
        .join(format!("{}.json", options.profile));
    let profile_json = read_profile_json(&profile_path)?;
    let bound = profile_save_set(&profile_json);
    validate_managed_launch_requirement(&options, bound.as_deref())?;
    let resolved = resolve_launch_save_set(&options, bound)?;
    if let Some(set) = resolved.selected
    {
        return run_managed_environment_launch(&options, &set, resolved.created_vault.as_deref());
    }
    if let Some(note) = resolved.unmanaged_note
        && !options.json
    {
        println!("note: {note}");
    }
    let report = launch_environment(
        options.game_root,
        options.profile,
        if options.wait
        {
            LaunchWait::Wait
        }
        else
        {
            LaunchWait::Detach
        },
    )?;
    return print_unmanaged_launch(&options, &report);
}

pub(in crate::cli) fn validate_environment_launch_flags(
    options: &EnvironmentLaunchOptions<'_>,
) -> Result<(), AppError>
{
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if options.shared && (options.save.explicit.is_some() || options.save.new.is_some())
    {
        return Err(usage_error(
            "--shared cannot be combined with --save-set or --new-save-set",
        ));
    }
    if options.save.explicit.is_some() && options.save.new.is_some()
    {
        return Err(usage_error(
            "--save-set and --new-save-set are mutually exclusive",
        ));
    }
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if (options.from_live || options.from_empty || options.from_set.is_some())
        && options.save.new.is_none()
    {
        return Err(usage_error(
            "--from-live, --from-empty and --from-set require --new-save-set",
        ));
    }
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if options.from_live && (options.from_empty || options.from_set.is_some())
    {
        return Err(usage_error(
            "--from-live cannot be combined with --from-empty or --from-set",
        ));
    }
    if options.from_empty && options.from_set.is_some()
    {
        return Err(usage_error(
            "--from-empty and --from-set are mutually exclusive",
        ));
    }
    if options.save.revision.is_some() && options.from_set.is_none()
    {
        return Err(usage_error("--revision requires --from-set"));
    }
    return Ok(());
}

pub(in crate::cli) fn validate_managed_launch_requirement(
    options: &EnvironmentLaunchOptions<'_>,
    bound: Option<&str>,
) -> Result<(), AppError>
{
    if options.shared || options.wait
    {
        return Ok(());
    }
    let default_vault = options.save.new.is_none()
        && options.save.explicit.is_none()
        && bound.is_none();
    let roots_resolve = default_vault
        && find_save_roots_for_launch(options.game_root, options.profile, options.save.roots)?
            .is_some();
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if options.save.new.is_some()
        || options.save.explicit.is_some()
        || bound.is_some()
        || roots_resolve
    {
        return Err(usage_error(
            "managed save sessions need to observe the game exit; re-run without \
             --no-wait, or pass --shared for an unmanaged launch",
        ));
    }
    return Ok(());
}

pub(in crate::cli) fn resolve_launch_save_set(
    options: &EnvironmentLaunchOptions<'_>,
    bound: Option<String>,
) -> Result<LaunchSaveSet, AppError>
{
    let mut created_vault = None;
    let mut unmanaged_note = None;
    let selected = if options.shared
    {
        None
    }
    else if let Some(name) = options.save.new.as_deref()
    {
        create_launch_save_vault(options, name)?;
        set_profile_save_set(options.game_root, options.profile, Some(name))?;
        Some(name.to_string())
    }
    else if let Some(name) = options.save.explicit.as_deref()
    {
        if !is_save_set_present(options.game_root, name)
        {
            return Err(usage_error(&format!(
                "save set `{name}` does not exist; create it with `saves set create` or pass --new-save-set"
            )));
        }
        Some(name.to_string())
    }
    else if let Some(bound) = bound
    {
        Some(bound)
    }
    else if let Some((roots, _adapter, _profile_name)) =
        find_save_roots_for_launch(options.game_root, options.profile, options.save.roots)?
    {
        let sources = save_root_sources(&roots);
        let (name, created) = ensure_environment_vault(options.game_root, options.profile, &sources)?;
        if created
        {
            created_vault = Some(name.clone());
        }
        Some(name)
    }
    else
    {
        unmanaged_note = Some(
            "no save root resolved, so this launch runs without a managed save session".to_string(),
        );
        None
    };
    return Ok(LaunchSaveSet {
        selected,
        created_vault,
        unmanaged_note,
    });
}

pub(in crate::cli) fn create_launch_save_vault(
    options: &EnvironmentLaunchOptions<'_>,
    name: &str,
) -> Result<(), AppError>
{
    if let Some(set) = options.from_set.as_deref()
    {
        create_save_set(
            options.game_root,
            name,
            None,
            NewSaveSetSource::FromSet {
                set,
                revision: options.save.revision.clone(),
            },
        )?;
        return Ok(());
    }
    let (roots, _adapter, _profile_name) =
        save_roots_for_command(options.game_root, Some(options.profile), options.save.roots)?;
    let sources = save_root_sources(&roots);
    let source = if options.from_empty
    {
        NewSaveSetSource::Empty(&sources)
    }
    else
    {
        NewSaveSetSource::Live(&sources)
    };
    create_save_set(options.game_root, name, None, source)?;
    return Ok(());
}

pub(in crate::cli) fn run_managed_environment_launch(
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

pub(in crate::cli) fn print_managed_launch_report(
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

pub(in crate::cli) fn print_unmanaged_launch(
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
