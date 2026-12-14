//! `foreign scan|state|diff|apply`: mod archives and the installs a foreign manager (Fluffy Manager) records.

use crate::prelude::{activate_profile_from_foreign, AppError, diff_foreign_state, DryRun, ForeignActivationReport, ForeignStateDiff, Path, PathBuf, read_active_profile, read_installed_ini, safe_name, scan_foreign_archives};
use super::{usage_error, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, PROFILE_FLAG, PROFILE_FLAG_REQUIRES_NAME, OutputMode, default_game_root_path};

pub(super) fn handle_foreign_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("foreign needs a subcommand: scan, state or diff"))?;
    let mut json = false;
    let mut apply = false;
    let mut path: Option<PathBuf> = None;
    let mut profile: Option<String> = None;
    let mut game_root: Option<PathBuf> = None;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--apply" => apply = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = Some(PathBuf::from(value));
            }
            PROFILE_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(PROFILE_FLAG_REQUIRES_NAME))?;
                profile = Some(safe_name(&value));
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => {
                if path.is_some()
                {
                    return Err(usage_error("foreign takes one path"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let Some(path) = path else {
        return Err(usage_error(
            "foreign scan needs a folder of archives; state/diff need an installed.ini",
        ));
    };
    return match subcommand.as_str()
    {
        "scan" => foreign_scan_report(&path, OutputMode::from_json(json)),
        "state" => foreign_state_report(&path, OutputMode::from_json(json)),
        "diff" =>
        {
            let diff = diff_foreign_state(
                &path,
                game_root.as_deref(),
                profile.as_deref(),
            )?;
            foreign_diff_report(&diff, OutputMode::from_json(json))
        }
        "apply" =>
        {
            let request = ForeignApplyRequest {
                path: path.clone(),
                game_root,
                profile,
                apply,
                json,
            };
            foreign_apply_command(request)
        }
        other => Err(AppError::Usage(format!(
            "unknown foreign subcommand `{other}`; expected scan, state, diff or apply"
        ))),
    };
}

pub(super) fn foreign_apply_command(request: ForeignApplyRequest) -> Result<(), AppError>
{
    let game_root = request
        .game_root
        .unwrap_or_else(default_game_root_path);
    let profile = request
        .profile
        .unwrap_or_else(|| read_active_profile(&game_root));
    let report = activate_profile_from_foreign(
        &game_root,
        &profile,
        &request.path,
        if request.apply
        {
            DryRun::Apply
        }
        else
        {
            DryRun::Check
        },
    )?;
    return foreign_apply_report(&report, OutputMode::from_json(request.json));
}

pub(super) fn foreign_apply_report(
    report: &ForeignActivationReport,
    json: OutputMode,
) -> Result<(), AppError>
{
    let json = json.is_json();
    if json
    {
        let text = serde_json::to_string_pretty(report)
            .map_err(|err| AppError::Tool(format!("serialize foreign apply: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    let suffix = if report.applied
    {
        "; activation written"
    }
    else if report.activated > 0
    {
        " (preview; pass --apply to enable)"
    }
    else
    {
        ""
    };
    println!(
        "profile {}: {} foreign mod(s), {} matched, {} activated, {} already enabled{}",
        report.profile,
        report.foreign_mods,
        report.matched.len(),
        report.activated,
        report.already_enabled,
        suffix
    );
    for name in &report.unmatched
    {
        println!("  unmatched: {name}");
    }
    return Ok(());
}

pub(super) struct ForeignApplyRequest
{
    pub(super) path: PathBuf,
    pub(super) game_root: Option<PathBuf>,
    pub(super) profile: Option<String>,
    pub(super) apply: bool,
    pub(super) json: bool,
}

pub(super) fn foreign_scan_report(directory: &Path, json: OutputMode) -> Result<(), AppError>
{
    let json = json.is_json();
    let archives = scan_foreign_archives(directory)?;
    if json
    {
        let text = serde_json::to_string_pretty(&archives)
            .map_err(|err| AppError::Tool(format!("serialize foreign scan: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "{} archive(s) in {}",
        archives.len(),
        directory.display()
    );
    for archive in &archives
    {
        let name = Path::new(&archive.path)
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        if let Some(error) = &archive.error
        {
            println!("  {name}: error: {error}");
            continue;
        }
        let metadata = archive
            .metadata
            .iter()
            .find(|metadata| metadata.name.is_some())
            .map(|metadata| {
                format!(
                    " [{}: {}]",
                    metadata.format,
                    metadata.name.as_deref().unwrap_or("")
                )
            })
            .unwrap_or_default();
        println!(
            "  {name}: {} entries, shape {}{metadata}",
            archive.entries,
            archive.shape.as_deref().unwrap_or("unknown")
        );
    }
    return Ok(());
}

pub(super) fn foreign_state_report(path: &Path, json: OutputMode) -> Result<(), AppError>
{
    let json = json.is_json();
    let mods = read_installed_ini(path)?;
    if json
    {
        let text = serde_json::to_string_pretty(&mods)
            .map_err(|err| AppError::Tool(format!("serialize foreign state: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("{} installed mod(s) in {}", mods.len(), path.display());
    for installed in &mods
    {
        let name = installed.name.as_deref().unwrap_or(&installed.section);
        let install_type = installed
            .install_type
            .as_deref()
            .map(|install_type| format!(" [{install_type}]"))
            .unwrap_or_default();
        println!(
            "  {name}: {} file(s){install_type}",
            installed.files.len()
        );
    }
    return Ok(());
}

/// How many differing paths the text report shows before summarizing.
pub(super) const FOREIGN_DIFF_SAMPLE: usize = 20;

pub(super) fn foreign_diff_report(diff: &ForeignStateDiff, json: OutputMode) -> Result<(), AppError>
{
    let json = json.is_json();
    if json
    {
        let text = serde_json::to_string_pretty(diff)
            .map_err(|err| AppError::Tool(format!("serialize foreign diff: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "installed files: {}; plan targets: {}",
        diff.installed_files, diff.plan_targets
    );
    if diff.profile.is_empty()
    {
        println!("(no --profile given: every installed file is reported as only-installed)");
    }
    print_foreign_paths("only installed", &diff.only_installed);
    print_foreign_paths("only plan", &diff.only_plan);
    return Ok(());
}

pub(super) fn print_foreign_paths(label: &str, paths: &[String])
{
    for path in paths.iter().take(FOREIGN_DIFF_SAMPLE)
    {
        println!("  {label}: {path}");
    }
    if paths.len() > FOREIGN_DIFF_SAMPLE
    {
        println!(
            "  {label}: … and {} more",
            paths.len() - FOREIGN_DIFF_SAMPLE
        );
    }
}
