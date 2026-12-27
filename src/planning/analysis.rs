mod entry_listing;
mod nested_archives;
mod wrap_manifest;
mod classification;
mod readme;

use self::entry_listing::{is_path_under_source, list_archive_entries, package_entries, package_folder_paths};
#[cfg(test)]
use self::entry_listing::parse_archive_listing_line;
use self::nested_archives::collect_nested_archive_inspections;
#[cfg(test)]
use self::nested_archives::DEEP_INSPECT_MAX_DEPTH;
use self::wrap_manifest::collect_wrap_manifest_roots;
pub(crate) use self::classification::{plugin_config_stem, plugin_stem};
use self::classification::{classify_entries, order_overlay_candidates};
#[cfg(test)]
use self::classification::mark_shared_payload_options;
use self::readme::{
    add_readme_install_options, apply_readme_author_sources, apply_readme_placement_instructions,
    apply_readme_placement_vetoes, attach_readme_archive_destinations, attach_readme_payload_evidence,
    collect_readme_documents, collect_readme_insights, collect_readme_instructions, mark_manual_payload_choice_groups,
};
#[cfg(test)]
use self::readme::{
    LineNeedle, README_PLACEMENT_TARGET_STRATEGY, game_name_aliases, has_game_root_mention, has_install_folder_name,
    has_line_token, has_load_before_marker, has_negated_requirement, has_readme_injectable_table,
    infer_source_from_line, is_candidate_ancestor, is_change_log_document, layout_file_name_matches, normalize_readme_line,
};
#[cfg(test)]
pub(crate) use self::readme::{
    load_after_target_from_contexts, load_after_target_from_line, load_before_target_from_contexts,
    load_before_target_from_line,
};

use crate::prelude::{
    AppError, BTreeSet, MultiVolumePart, PackageEntry, PackageKind, PackageReport, Path, classify_package_shape,
    collect_manual_payloads_for_context, collect_package_metadata, external_container, multi_volume_part, normalize_path,
    synthesize_unrecognized_payloads,
};

/// Analysis switches. `deep` inspects archives nested inside the package
/// (bounded by depth and the shared extraction budget) so their shapes are
/// reported before import.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct AnalyzeOptions
{
    pub(crate) deep: bool,
}

/// Option-group source roots detected in a package, normalized for `--include`.
/// Used by `--all-options` so optional folders are a deliberate choice rather
/// than silently skipped.
pub(crate) fn detected_option_sources(report: &PackageReport) -> BTreeSet<String>
{
    return report
        .option_groups
        .iter()
        .map(|option| normalize_path(option))
        .filter(|option| !option.is_empty() && option != ".")
        .collect();
}

pub(crate) fn analyze_package(package: &Path, game_root: &Path) -> Result<PackageReport, AppError>
{
    return analyze_package_with_options(package, game_root, AnalyzeOptions::default());
}

pub(crate) fn analyze_package_with_options(
    package: &Path,
    game_root: &Path,
    options: AnalyzeOptions,
) -> Result<PackageReport, AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    let kind = package_kind_or_error(package, &context)?;
    let entries = package_entries(package)?;
    let mut report = empty_package_report(package, game_root, kind, entries);
    collect_wrap_manifest_roots(&mut report)?;
    classify_entries(&mut report, &context);
    report.manual_payloads = collect_manual_payloads_for_context(
        &context,
        &report.entries,
        &report.install_candidates,
    );
    report.package_metadata = collect_package_metadata(&report.package, &report.entries);
    let shape_rules = context.shape_rules();
    report.shape = Some(classify_package_shape(&report.entries, &shape_rules));
    collect_readme_documents(&mut report)?;
    apply_readme_placement_vetoes(&mut report, &context);
    // Install options are discovered before instructions are parsed so a readme
    // inside one variant can be kept from borrowing its sibling's files.
    add_readme_install_options(&mut report);
    collect_readme_instructions(&mut report, &context);
    apply_readme_placement_instructions(&mut report);
    apply_readme_author_sources(&mut report);
    order_overlay_candidates(&mut report.install_candidates);
    attach_readme_archive_destinations(&mut report, &context);
    let synthesize_unrecognized_payloads_value = synthesize_unrecognized_payloads(
        &report.entries,
        &report.install_candidates,
        &report.manual_payloads,
        &report.option_groups,
    );
    report.manual_payloads.extend(synthesize_unrecognized_payloads_value);
    attach_readme_payload_evidence(&mut report);
    mark_manual_payload_choice_groups(&mut report);
    collect_readme_insights(&mut report, &context);
    if options.deep
    {
        collect_nested_archive_inspections(&mut report, &shape_rules)?;
    }
    return Ok(report);
}

fn package_kind_or_error(package: &Path, context: &crate::game::GameContext) -> Result<PackageKind, AppError>
{
    // A later volume of a split archive cannot be read on its own; point at the
    // first volume rather than failing with the extractor's raw error.
    if let MultiVolumePart::Later(number) = multi_volume_part(package)
    {
        return Err(AppError::Usage(format!(
            "`{}` is volume {number} of a multi-volume archive; import the first volume (…part1) and keep every part beside it",
            package.display()
        )));
    }
    if let Some(kind) = PackageKind::from_path(package)
    {
        return Ok(kind);
    }
    // A known external-tool container is a deliberate hand-off, not an unknown
    // format: name the tool so the refusal is actionable.
    let extension = package
        .extension()
        .map(|extension| extension.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if let Some((tool, reason)) = context.manual_payload_rule(&extension)
    {
        return Err(AppError::Usage(format!(
            "`{}` is a .{extension} package: {reason}; import it with {tool} on the game install instead",
            package.display()
        )));
    }
    if let Some(container) = external_container(&extension)
    {
        return Err(AppError::Usage(format!(
            "`{}` is a .{extension} package: {}; import it with {} on the game install instead",
            package.display(),
            container.guidance,
            container.tool
        )));
    }
    return Err(AppError::Usage(format!(
        "unsupported package type; expected folder, .zip, .7z, .rar, or .wrap: {}",
        package.display()
    )));
}

fn empty_package_report(
    package: &Path,
    game_root: &Path,
    kind: PackageKind,
    entries: Vec<PackageEntry>,
) -> PackageReport
{
    return PackageReport {
        package: package.to_path_buf(),
        game_root: game_root.to_path_buf(),
        kind,
        entries,
        readmes: Vec::new(),
        readme_documents: Vec::new(),
        readme_instructions: Vec::new(),
        readme_insights: Vec::new(),
        manifest_roots: Vec::new(),
        component_paths: BTreeSet::new(),
        install_candidates: Vec::new(),
        option_groups: Vec::new(),
        conditional_sources: Vec::new(),
        context_hints: BTreeSet::new(),
        risks: BTreeSet::new(),
        manual_payloads: Vec::new(),
        package_metadata: Vec::new(),
        shape: None,
        nested: Vec::new(),
    };
}

#[cfg(test)]
mod tests;
