//! `update all`: plan and apply every available update.

use super::{AppError, default_game_root_path, usage_error, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, PathBuf, read_active_profile, build_update_plan, UpdatePlanRequest, print_json_report, print_update_plan_text, parse_archives, update_progress_printer, apply_update_plan, UpdateApplyRequest};

pub(in crate::cli) fn handle_update_all_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut profile: Option<String> = None;
    let mut scope = "imported".to_string();
    let mut archive_values: Vec<String> = Vec::new();
    let mut yes = false;
    let mut dry_run = false;
    let mut stop_on_error = crate::settings::is_update_stop_on_error();
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--scope" => {
                scope = iter
                    .next()
                    .ok_or_else(|| usage_error("--scope needs imported or profile"))?
            }
            "--stop-on-error" => stop_on_error = true,
            "--continue-on-error" => stop_on_error = false,
            "--archive" => {
                if let Some(value) = iter.next()
                {
                    archive_values.push(value);
                }
            }
            "--yes" => yes = true,
            "--dry-run" => dry_run = true,
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => {
                if profile.is_some()
                {
                    return Err(usage_error("update all takes at most one profile"));
                }
                profile = Some(other.to_string());
            }
        }
    }
    if !matches!(scope.as_str(), "imported" | "profile")
    {
        return Err(usage_error("update all --scope must be imported or profile"));
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let plan = build_update_plan(UpdatePlanRequest {
        game_root: &game_root,
        profile_name: &profile,
        mod_id: None,
        include_dependencies: true,
        profile_only: scope == "profile",
    })?;
    if !yes || dry_run
    {
        if json
        {
            print_json_report(&plan)?;
        }
        else
        {
            print_update_plan_text(&plan);
            if !yes
            {
                println!("review only; re-run with --yes (and --archive id=path for local files) to apply");
            }
        }
        return Ok(());
    }
    let archives = parse_archives(&archive_values)?;
    crate::reporting::set_quiet(json);
    let printer = update_progress_printer(json);
    let report = apply_update_plan(UpdateApplyRequest {
        game_root: &game_root,
        plan_id: &plan.plan_id,
        archives: &archives,
        redeploy: true,
        stop_on_error,
        progress: Some(&printer),
    })?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "batch: {}  status: {}",
        report.batch.batch_id, report.batch.status
    );
    for item in &report.batch.items
    {
        println!(
            "  {}  {} -> {}  {}{}",
            item.mod_id,
            item.from_version
                .clone()
                .unwrap_or_else(|| "(unknown)".to_string()),
            item.to_version,
            item.status,
            item.error
                .as_ref()
                .map(|error| format!("  ({error})"))
                .unwrap_or_default()
        );
    }
    if let Some(root) = &report.environment_rebuilt
    {
        println!("rebuilt environment: {root}");
    }
    for note in &report.batch.notes
    {
        println!("note: {note}");
    }
    return Ok(());
}
