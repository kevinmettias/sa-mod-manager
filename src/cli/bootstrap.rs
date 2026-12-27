//! `bootstrap`, `bootstrap-plan`, `bootstrap-install|uninstall` and `bootstrap-status`: the runtime files a run does not copy.

use crate::prelude::{AppError, collect_bootstrap_installs, collect_bootstrap_plan, collect_bootstrap_report, DryRun, install_bootstrap, learn_bootstrap_baseline, PathBuf, read_active_profile, safe_name, uninstall_bootstrap};
use super::{default_game_root_path, GAME_FLAG, usage_error, GAME_FLAG_REQUIRES_PATH};

/// List the runtime/bootstrap files a run will not copy, with their exact
/// source and destination, so the manual layer can be installed deliberately.
pub(super) fn handle_bootstrap_plan_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut profile: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if profile.is_some()
                {
                    return Err(usage_error("bootstrap-plan takes at most one profile"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let plan = collect_bootstrap_plan(&game_root, &profile)?;
    if json
    {
        let text = serde_json::to_string_pretty(&plan)
            .map_err(|err| AppError::Tool(format!("serialize bootstrap plan: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("profile: {}", plan.profile);
    println!(
        "{} runtime/bootstrap file(s): {} present ({} identical), {} missing",
        plan.files.len(),
        plan.present,
        plan.identical,
        plan.missing
    );
    for file in &plan.files
    {
        let state = if file.identical
        {
            "identical"
        }
        else if file.exists
        {
            "present, differs"
        }
        else
        {
            "missing"
        };
        let install_note = if file.installable
        {
            ""
        }
        else
        {
            " [not installed by bootstrap-install]"
        };
        println!(
            "  {}: {} [{state}] <- {} ({}){install_note}",
            file.mod_id, file.destination, file.source, file.reason
        );
    }
    return Ok(());
}

/// Which way a bootstrap command runs.
#[derive(Clone, Copy)]
pub(super) enum BootstrapAction
{
    Install,
    Uninstall,
}

impl BootstrapAction
{
    pub(super) fn is_uninstall(self) -> bool
    {
        return matches!(self, BootstrapAction::Uninstall);
    }
}

/// Install or uninstall one mod's bootstrap roots as a reversible runtime
/// layer. Individual runtime files inside ordinary roots are not installed
/// here; this command is for a provider the user chose.
pub(super) fn handle_bootstrap_install_command(
    arguments: Vec<String>,
    action: BootstrapAction,
) -> Result<(), AppError>
{
    let uninstall = action.is_uninstall();
    let mut dry_run = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut mod_id: Option<String> = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--dry-run" => dry_run = true,
            "--json" => json = true,
            GAME_FLAG =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if mod_id.is_some()
                {
                    return Err(usage_error("bootstrap install takes one mod id"));
                }
                mod_id = Some(other.to_string());
            }
        }
    }
    let Some(mod_id) = mod_id
    else
    {
        return Err(usage_error("bootstrap-install needs a mod id"));
    };
    let report = if uninstall
    {
        uninstall_bootstrap(&game_root, &mod_id, DryRun::from_dry_run(dry_run))?
    }
    else
    {
        install_bootstrap(&game_root, &mod_id, DryRun::from_dry_run(dry_run))?
    };
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize bootstrap install: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    let verb = if uninstall { "uninstall" } else { "install" };
    let suffix = if report.dry_run { " (dry run)" } else { "" };
    println!(
        "bootstrap {verb} `{}`{suffix}: {} action(s)",
        report.mod_id,
        report.actions.len()
    );
    for action in &report.actions
    {
        let backup = action
            .backup
            .as_deref()
            .map(|backup| format!(" (backup {backup})"))
            .unwrap_or_default();
        println!("  {}: {}{backup}", action.action, action.destination);
    }
    for skipped in &report.skipped
    {
        println!("  skipped (game executable): {skipped}");
    }
    return Ok(());
}

/// Report the health of recorded bootstrap installs: whether each file still
/// matches what the install wrote, is missing, or was changed by something else.
pub(super) fn handle_bootstrap_status_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
        }
    }
    let installs = collect_bootstrap_installs(&game_root);
    if json
    {
        let text = serde_json::to_string_pretty(&installs)
            .map_err(|err| AppError::Tool(format!("serialize bootstrap installs: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("{} bootstrap install(s)", installs.len());
    for install in &installs
    {
        println!(
            "  {}: {} file(s), installed unix {}, {} changed, {} missing",
            install.mod_id,
            install.files.len(),
            install.installed_unix,
            install.changed,
            install.missing
        );
        for file in &install.files
        {
            println!("    {}: {}", file.state, file.destination);
        }
    }
    return Ok(());
}

pub(super) fn handle_bootstrap_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut learn = false;
    let mut game_root = None;
    let mut subcommand = "verify".to_string();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--learn" => learn = true,
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = Some(PathBuf::from(value));
            }
            other if other.starts_with("--") => {
                return Err(AppError::CommandLine(format!("unexpected argument `{other}`")));
            }
            other => subcommand = other.to_string(),
        }
    }
    if subcommand != "verify"
    {
        return Err(AppError::CommandLine(format!(
            "unknown bootstrap subcommand `{subcommand}`; expected verify"
        )));
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    let report = collect_bootstrap_report(&game_root);
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize bootstrap report: {err}")))?;
        println!("{text}");
    }
    else
    {
        println!("bootstrap: {}", report.game_root);
        for check in &report.checks
        {
            let status = if check.ok { "ok" } else if check.required { "MISSING" } else { "warn" };
            println!("[{status}] {}: {}", check.label, check.detail);
            if !check.ok
            {
                println!("  path: {}", check.path);
            }
        }
        println!(
            "summary: {} required error(s), {} optional warning(s)",
            report.errors, report.warnings
        );
    }
    if learn
    {
        let path = learn_bootstrap_baseline(&game_root)?;
        println!("baseline: {}", path.display());
    }
    if report.errors > 0
    {
        std::process::exit(1);
    }
    return Ok(());
}
