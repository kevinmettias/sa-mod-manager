//! Operations for the analyzer's install candidates: whole roots, or file by file when one folder holds several kinds.

use super::{PackageReport, CommandOptions, PlanBuildCollections, PlanBuildContext, SourceStatsIndex, BTreeMap, BTreeSet, TargetKind, normalize_path, target_kind, PackageShape, PackageEntry, InstallCandidate, adapter_overlay_target, target_root_for, honest_target_kind, is_excluded_path, is_optional_source, is_option_selected, InstallOperation, collapse_modloader_source, file_name, adapter_unknown_folder_target, is_source_inside_option, option_paths_under, is_options_payload_variants, selected_option_sources, decomposed_option_sources, is_source_file, is_readme_name, decomposed_destination, DecomposedChild, package_component_target_root};
use crate::prelude::{PlanPlacement, TargetStrategy};

pub(super) fn add_candidate_operations(
    report: &PackageReport,
    options: &CommandOptions,
    placement: &PlanPlacement,
    package_id: &str,
    collections: &mut PlanBuildCollections,
)
{
    let mut context = PlanBuildContext {
        report,
        options,
        placement,
        package_id,
        operations: collections.operations,
        warnings: collections.warnings,
    };
    let index = SourceStatsIndex::new(report);
    // A source folder can produce more than one candidate when its files
    // belong in different places. Copying the whole folder to each of those
    // targets would duplicate files (and put them where they do not load), so
    // in that case install each candidate's files individually.
    let mut kinds_by_source: BTreeMap<String, BTreeSet<TargetKind>> = BTreeMap::new();
    for candidate in &report.install_candidates
    {
        let source = wrapper_stripped_source(
            normalize_path(&candidate.source_root),
            report.shape,
            &report.entries,
        );
        kinds_by_source
            .entry(source)
            .or_default()
            .insert(target_kind(candidate));
    }
    for candidate in &report.install_candidates
    {
        let source = wrapper_stripped_source(
            normalize_path(&candidate.source_root),
            report.shape,
            &report.entries,
        );
        let split = kinds_by_source
            .get(&source)
            .map(|kinds| kinds.len() > 1)
            .unwrap_or(false);
        if split && !candidate.file_paths.is_empty()
        {
            push_split_operations(candidate, &source, &index, &mut context);
        }
        else
        {
            push_plan_operation(candidate, &index, &mut context);
        }
    }
}

/// A wrapper-shaped package (everything under one top-level folder) should
/// install that folder's contents, not a copy of the wrapper itself. Only the
/// package-root source is rewritten; an explicit inner source is left alone.
pub(super) fn wrapper_stripped_source(
    source: String,
    shape: Option<PackageShape>,
    entries: &[PackageEntry],
) -> String
{
    if shape != Some(PackageShape::WrapperFolder) || source != "."
    {
        return source;
    }
    return common_top_folder(entries).unwrap_or(source);
}

pub(super) fn common_top_folder(entries: &[PackageEntry]) -> Option<String>
{
    let mut top: Option<String> = None;
    for entry in entries.iter().filter(|entry| !entry.is_dir)
    {
        let normalized = normalize_path(&entry.path);
        let first = normalized.split('/').next()?;
        if first.is_empty() || !normalized.contains('/')
        {
            // A file at the package root means this is not a pure wrapper.
            return None;
        }
        match &top
        {
            Some(existing) if existing != first => return None,
            Some(_) => {}
            None => top = Some(first.to_string()),
        }
    }
    return top;
}

pub(super) fn push_split_operations(
    candidate: &InstallCandidate,
    source: &str,
    index: &SourceStatsIndex,
    context: &mut PlanBuildContext<'_>,
)
{
    // A split source installs file by file, so each file is judged on its own:
    // one inside an unselected option is skipped, the rest install. Judging
    // the source dropped every file of it as soon as it held an option.
    let option_groups = &context.report.option_groups;
    let target_kind = target_kind(candidate);
    let target_root = adapter_overlay_target(context.placement, source)
        .unwrap_or_else(|| target_root_for(context.placement, &target_kind, context.package_id));
    let target_kind = honest_target_kind(target_kind, context.placement);
    for file in &candidate.file_paths
    {
        let file = normalize_path(file);
        if is_excluded_path(&file, &context.options.excludes)
        {
            continue;
        }
        let optional = is_optional_source(&file, option_groups);
        if optional && !is_option_selected(&context.options.includes, &file, option_groups)
        {
            context
                .warnings
                .push(format!("optional source skipped: {file}"));
            continue;
        }
        let stats = index.stats(&file);
        if stats.file_count == 0
        {
            continue;
        }
        let mut notes: Vec<String> = candidate.notes.iter().cloned().collect();
        notes.push(format!("split install of {source}: {file}"));
        context.operations.push(InstallOperation {
            source_root: file,
            target_kind: target_kind.clone(),
            target_root: target_root.clone(),
            file_count: stats.file_count,
            total_bytes: stats.total_bytes,
            notes,
            optional,
        });
    }
}

pub(super) fn push_plan_operation(
    candidate: &InstallCandidate,
    index: &SourceStatsIndex,
    context: &mut PlanBuildContext,
)
{
    let source = wrapper_stripped_source(
        normalize_path(&candidate.source_root),
        context.report.shape,
        &context.report.entries,
    );
    let source = collapse_modloader_source(context.report, context.placement, &source);
    if is_excluded_path(&source, &context.options.excludes)
    {
        return;
    }
    let target_kind = target_kind(candidate);
    let target_root = if let Some(component) = &candidate.package_component
        && let Some(root) = package_component_target_root(
            context.placement,
            component,
            context.package_id,
        )
    {
        root
    }
    else if candidate.target == TargetStrategy::LoaderRoot
    {
        // The loader distribution's own tree installs into the game's loader
        // folder; sandboxing it would hide its plugins from the loader.
        let Some(layout) = crate::workspace::modloader_layout(&context.options.game_root) else
        {
            return;
        };
        layout.folder
    }
    else if candidate.target == TargetStrategy::EngineFolder
    {
        // ENB's engine folder keeps its name beside the game executable.
        context.options.game_root.join(file_name(&source))
    }
    else
    {
        // A single-file root's target is the folder the file goes into: a
        // loose `Mods/items.xtbl` keeps its `Mods/` folder, never a target
        // named after the file itself.
        let source_is_file = context.report.entries.iter().any(|entry| {
            return !entry.is_dir && normalize_path(&entry.path).eq_ignore_ascii_case(&source);
        });
        let overlay_source = if source_is_file
        {
            source.rsplit_once('/').map(|(folder, _)| folder).unwrap_or("")
        }
        else
        {
            source.as_str()
        };
        adapter_overlay_target(context.placement, overlay_source)
            .or_else(|| {
                if target_kind == TargetKind::MODLOADER
                {
                    adapter_unknown_folder_target(context.placement, &source, candidate)
                }
                else
                {
                    None
                }
            })
            .unwrap_or_else(|| {
                target_root_for(
                    context.placement,
                    &target_kind,
                    context.package_id,
                )
            })
    };
    let target_kind = honest_target_kind(target_kind, context.placement);
    let option_groups = &context.report.option_groups;
    let inside_option = is_source_inside_option(option_groups, &source);
    if inside_option && !is_option_selected(&context.options.includes, &source, option_groups)
    {
        context
            .warnings
            .push(format!("optional source skipped: {source}"));
        return;
    }
    let contains_option = !option_paths_under(option_groups, &source).is_empty();
    if contains_option
    {
        // A payload holding choices installs its non-option subtrees; a payload
        // whose versions *are* the choice (HD/SD) installs nothing until one is
        // chosen, and then the chosen one with whatever every version shares.
        let roots = if is_options_payload_variants(option_groups, &source)
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            && selected_option_sources(&source, context).is_empty()
        {
            Vec::new()
        }
        else
        {
            decomposed_option_sources(
                context.report,
                &source,
                &context.options.includes,
                option_groups,
            )
        };
        if roots.is_empty()
        {
            context
                .warnings
                .push(format!("optional source skipped: {source}"));
            return;
        }
        for child in roots
        {
            // The readme beside a payload's folders documents it; it is no root.
            let readme = is_source_file(&child, &context.report.entries) && is_readme_name(file_name(&child));
            if readme
            {
                continue;
            }
            let stats = index.stats(&child);
            if stats.file_count == 0
            {
                continue;
            }
            let destination = decomposed_destination(
                DecomposedChild {
                    child: &child,
                    source: &source,
                },
                target_kind.clone(),
                &target_root,
                context,
            );
            let child_kind = destination.kind;
            let child_target = destination.target;
            let optional_child = context.report.conditional_sources.iter().any(|source| {
                normalize_path(source).eq_ignore_ascii_case(&child)
            });
            context.operations.push(InstallOperation {
                source_root: child,
                target_kind: child_kind,
                target_root: child_target,
                file_count: stats.file_count,
                total_bytes: stats.total_bytes,
                notes: candidate.notes.iter().cloned().collect(),
                optional: optional_child,
            });
        }
        return;
    }
    // The operation copies the whole source tree, so it is sized from the
    // package entries, not the candidate's totals: a candidate created for one
    // component (a mission script) can name a folder while counting only that
    // component's files.
    let stats = index.stats(&source);
    context.operations.push(InstallOperation {
        source_root: source,
        target_kind,
        target_root,
        file_count: stats.file_count,
        total_bytes: stats.total_bytes,
        notes: candidate.notes.iter().cloned().collect(),
        optional: false,
    });
}
