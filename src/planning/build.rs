use crate::prelude::*;

mod source_stats;
mod path_relations;
mod selection;
mod target_placement;
mod apply_order;
mod manifest_operations;
mod candidate_operations;
mod modloader_containers;
mod option_payloads;
mod readme;
mod option_overlays;
mod script_plugin_placement;
mod plan_assembly;
mod proposed_operations;

use self::source_stats::SourceStatsIndex;
use self::path_relations::{
    has_source_overlap, is_path_within, is_same_source_root, is_same_target_root, is_source_file,
    is_strictly_contained_by_source,
};
pub(crate) use self::selection::is_excluded_path;
use self::selection::{
    includes_with_recorded_choices, is_include_naming_source, is_option_selected, is_optional_source,
    is_source_inside_option, selected_option_sources, skipped_options, warn_unapplied_excludes,
    warn_unmatched_includes,
};
use self::target_placement::{
    adapter_overlay_target, adapter_unknown_folder_target,
    package_component_target_root, target_kind, target_root_for,
};
pub(crate) use self::apply_order::sort_operations_for_apply;
pub(crate) use self::proposed_operations::{add_plugin_proposed_operations, propose_operations_with_plugins};
use self::manifest_operations::{ManifestPlanContext, add_manifest_operations};
use self::candidate_operations::add_candidate_operations;
use self::modloader_containers::{LOADER_EXTRA_PARTS, collapse_modloader_source, loader_folder_children};
use self::option_payloads::{
    DecomposedChild, decomposed_destination, decomposed_option_sources, is_options_payload_variants,
    option_paths_under,
};
#[cfg(test)]
pub(crate) use self::readme::PACKAGE_GTA3_IMG_TARGET;
pub(crate) use self::readme::{ReadmeCopyInstallRoot, readme_copy_install_root};
use self::readme::{PlanReadmeContext, add_readme_operations};
use self::option_overlays::{order_overlay_operations, retarget_option_overlays};
use self::script_plugin_placement::{ScriptPluginPlacement, place_script_plugins_for_runtime};
use self::plan_assembly::{build_plan_warnings, is_documentation_file_name, make_install_plan};

use crate::settings::ReadmeThresholds;

pub(crate) fn build_install_plan(report: &PackageReport, options: &CommandOptions) -> InstallPlan
{
    return build_install_plan_with_id(report, options, None);
}

/// Build a plan under an explicit mod id. An update of an already-imported mod
/// uses its existing id even when the release archive has a different name, so
/// the library path, config and ModLoader target stay stable.
pub(crate) fn build_install_plan_with_id(
    report: &PackageReport,
    options: &CommandOptions,
    id_override: Option<&str>,
) -> InstallPlan
{
    return build_install_plan_with_thresholds(
        report,
        options,
        ReadmeThresholds::from_settings(),
        id_override,
    );
}

/// Build a plan with explicit readme thresholds instead of the process-global
/// config. Production calls [`build_install_plan`]; tests pass fixed thresholds so
/// their assertions do not depend on the developer's local config file.
#[cfg(test)]
pub(crate) fn build_install_plan_with(
    report: &PackageReport,
    options: &CommandOptions,
    thresholds: ReadmeThresholds,
) -> InstallPlan
{
    return build_install_plan_with_thresholds(report, options, thresholds, None);
}

fn build_install_plan_with_thresholds(
    report: &PackageReport,
    options: &CommandOptions,
    thresholds: ReadmeThresholds,
    id_override: Option<&str>,
) -> InstallPlan
{
    let package_id = id_override
        .map(safe_name)
        .unwrap_or_else(|| package_id(&report.package));
    // Resolve placement once for the whole plan instead of rediscovering the
    // install and loading package data for every candidate and readme target.
    let placement = PlanPlacement::resolve(&options.game_root);
    let mut operations = Vec::new();
    let mut warnings = build_plan_warnings(report);
    let mut collections = PlanBuildCollections {
        operations: &mut operations,
        warnings: &mut warnings,
    };
    // Index the package's files once, shared by whichever operation path runs,
    // instead of rescanning every entry per source.
    let index = SourceStatsIndex::new(report);
    if !report.manifest_roots.is_empty()
    {
        let manifest = ManifestPlanContext {
            index: &index,
            options,
            placement: &placement,
            package_id: &package_id,
        };
        add_manifest_operations(report, &manifest, &mut collections);
    }
    else
    {
        // The package's own layout is authoritative: its candidates describe
        // where every file actually sits. Readme prose is layered on top only
        // for sources the candidate set does not already place, so generic
        // "how to install a CLEO mod" guidance cannot rewrite the plan for a
        // self-describing package.
        add_candidate_operations(report, options, &placement, &package_id, &mut collections);
        add_readme_operations(
            PlanReadmeContext {
                report,
                index: &index,
                options,
                placement: &placement,
                package_id: &package_id,
                auto_confidence: thresholds.auto,
            },
            &mut collections,
        );
    }

    warnings.sort();
    warnings.dedup();

    let parts = CompletedPlanParts {
        package_id,
        operations,
        warnings,
    };
    let mut plan = make_install_plan(report, options, parts);
    // After the plan splits whole folders: each plugin file then has its own root.
    let placement = ScriptPluginPlacement {
        game_root: &options.game_root,
        entries: &report.entries,
    };
    place_script_plugins_for_runtime(&placement, &mut plan.operations, &mut plan.warnings);
    warn_unapplied_excludes(&mut plan, &options.excludes);
    warn_unmatched_includes(&mut plan, report, &options.includes);
    return plan;
}

#[cfg(test)]
mod tests;
