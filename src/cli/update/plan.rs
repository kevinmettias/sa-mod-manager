//! `update plan`: the update plan, and its text report.

use super::{AppError, BTreeSet, default_game_root_path, usage_error, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, PathBuf, read_active_profile, build_update_plan, UpdatePlanRequest, write_update_plan, print_json_report, UpdatePlan, human_bytes};

pub(in crate::cli) fn handle_update_plan_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut profile: Option<String> = None;
    let mut mod_id: Option<String> = None;
    let mut excludes: BTreeSet<String> = BTreeSet::new();
    let mut include_dependencies = true;
    let mut profile_only = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--mod" => mod_id = iter.next(),
            "--exclude" =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--exclude needs a mod id"))?;
                excludes.insert(value);
            }
            "--no-dependencies" => include_dependencies = false,
            "--profile-only" => profile_only = true,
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
                    return Err(usage_error("update plan takes at most one profile"));
                }
                profile = Some(other.to_string());
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let mut plan = build_update_plan(UpdatePlanRequest {
        game_root: &game_root,
        profile_name: &profile,
        mod_id: mod_id.as_deref(),
        include_dependencies,
        profile_only,
    })?;
    if !excludes.is_empty()
    {
        for item in &mut plan.items
        {
            if excludes.contains(&item.mod_id)
            {
                item.include = false;
            }
        }
        write_update_plan(&game_root, &plan)?;
    }
    if json
    {
        print_json_report(&plan)?;
        return Ok(());
    }
    print_update_plan_text(&plan);
    return Ok(());
}

pub(in crate::cli) fn print_update_plan_text(plan: &UpdatePlan)
{
    println!("plan: {} (profile {})", plan.plan_id, plan.profile);
    if plan.items.is_empty()
    {
        println!("  no confirmed updates are available");
    }
    for item in &plan.items
    {
        println!(
            "  {}  {} -> {}{}  ({})",
            item.mod_id,
            item.from_version
                .clone()
                .unwrap_or_else(|| "(unknown)".to_string()),
            item.to_version,
            if item.is_dependency
            {
                "  [dependency]"
            }
            else
            {
                ""
            },
            item.source_kind
        );
        if let Some(page) = &item.page_url
        {
            println!("    page: {page}");
        }
        if let Some(size) = item.download.size
        {
            println!("    size: {}", human_bytes(size));
        }
        if let Some(compatibility) = &item.compatibility
        {
            println!("    compatibility: {compatibility}");
        }
    }
    for skipped in &plan.skipped
    {
        println!("  skipped: {skipped}");
    }
    for note in &plan.notes
    {
        println!("  note: {note}");
    }
}
