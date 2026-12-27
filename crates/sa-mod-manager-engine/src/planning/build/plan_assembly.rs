//! The finished plan assembled from its collected operations: user data dropped, duplicates collapsed, overlays routed and options listed.

use super::{AppError, PackageReport, InstallOperation, BTreeSet, normalize_path, CommandOptions, CompletedPlanParts, InstallPlan, PlanPlacement, retarget_option_overlays, order_overlay_operations, includes_with_recorded_choices, skipped_options, is_readme_name};

pub(super) fn build_plan_warnings(report: &PackageReport) -> Vec<String>
{
    let mut warnings = report.risks.iter().cloned().collect::<Vec<_>>();
    let context_hints = report.context_hints.iter().cloned();
    warnings.extend(context_hints);
    return warnings;
}

/// Collapse operations that install the same source to the same place with
/// the same semantics. Several detection passes (and readme sentences) can
/// legitimately point at one root; only one copy should be planned for it.
pub(super) fn dedupe_operations(operations: &mut Vec<InstallOperation>)
{
    let mut seen: BTreeSet<(String, String, String)> = BTreeSet::new();
    operations.retain(|operation| {
        let key = (
            normalize_path(&operation.source_root).to_ascii_lowercase(),
            normalize_path(&operation.target_root.display().to_string()).to_ascii_lowercase(),
            operation.target_kind.to_string(),
        );
        return seen.insert(key);
    });
}

pub(super) fn make_install_plan(
    report: &PackageReport,
    options: &CommandOptions,
    parts: CompletedPlanParts,
) -> InstallPlan
{
    let mut operations = parts.operations;
    let mut warnings = parts.warnings;
    drop_user_data_operations(report, options, &mut operations, &mut warnings);
    let reshade_shader_operations_value = crate::planning::graphics_overlay::reshade_shader_operations(
        report,
        &options.game_root,
    );
    operations.extend(reshade_shader_operations_value);
    crate::planning::plan_dedupe::collapse_covered_operations(&mut operations, report);
    crate::planning::plan_dedupe::split_enclosing_operations(&mut operations, report);
    dedupe_operations(&mut operations);
    let placement = PlanPlacement::resolve(&options.game_root);
    retarget_option_overlays(&mut operations, report, &placement);
    warnings.extend(
        crate::planning::plan_dedupe::selected_option_collisions(&operations, report)
            .iter()
            .map(crate::planning::plan_dedupe::option_collision_message),
    );
    order_overlay_operations(&mut operations);
    let includes = includes_with_recorded_choices(report, &operations, &options.includes);
    return InstallPlan {
        package_id: parts.package_id,
        package: report.package.clone(),
        game_root: options.game_root.clone(),
        profile: options.profile.clone(),
        operations,
        skipped_options: skipped_options(report, &includes),
        included_options: includes.into_iter().collect(),
        warnings,
        selection_warnings: Vec::new(),
    };
}

/// A package of game saves and the user-profile files written beside them has
/// nothing to install into the game; the save folder (and the save commands)
/// own that data. Drop such operations so the plan is empty and the manual
/// payloads explain what to do instead. A stray save in a real mod package is
/// not enough: the source must contain a save *and* no non-document file that
/// is not user data.
pub(super) fn drop_user_data_operations(
    report: &PackageReport,
    options: &CommandOptions,
    operations: &mut Vec<InstallOperation>,
    warnings: &mut Vec<String>,
)
{
    let context = crate::game::GameContext::resolve(&options.game_root);
    operations.retain(|operation| {
        let source = normalize_path(&operation.source_root).to_ascii_lowercase();
        let names: Vec<&str> = report
            .entries
            .iter()
            .filter(|entry| !entry.is_dir)
            .filter(|entry| {
                let path = normalize_path(&entry.path).to_ascii_lowercase();
                source == "."
                    || path == source
                    || path.starts_with(&format!("{source}/"))
            })
            .filter_map(|entry| entry.path.rsplit('/').next())
            .filter(|name| !is_documentation_file_name(name))
            .collect();
        let user_data_only = is_user_data_only(&context, &names).unwrap_or_else(|error| {
            // The plan is shown with the reason; an install of it is refused.
            let warning = format!("which files are saves is not known: {error}");
            if !warnings.contains(&warning)
            {
                warnings.push(warning);
            }
            return false;
        });
        if user_data_only
        {
            warnings.push(format!(
                "user-data source skipped: {} (use the save folder, not the game root)",
                operation.source_root
            ));
        }
        return !user_data_only;
    });
}

/// Whether `names` hold a save and nothing but player data.
fn is_user_data_only(context: &crate::game::GameContext, names: &[&str]) -> Result<bool, AppError>
{
    let mut has_save = false;
    for name in names
    {
        if context.is_save_file_name(name)?
        {
            has_save = true;
        }
        else if !context.is_declared_user_data_name(name)
        {
            return Ok(false);
        }
    }
    return Ok(has_save);
}

pub(super) fn is_documentation_file_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    if is_readme_name(&lower)
    {
        return true;
    }
    let Some((_, extension)) = lower.rsplit_once('.') else {
        return false;
    };
    // extension-vocabulary: allow: generic documentation file formats recognized by the host planner
    return matches!(
        extension,
        "txt" | "md" | "html" | "htm" | "url" | "lnk" | "jpg" | "jpeg" | "png" | "nfo"
    );
}
