//! A payload that holds option folders, split into its non-option roots and the selected options, and where each root lands.

use super::{variant_family_key, file_name, TargetKind, Path, PlanBuildContext, is_runtime_layer_file, normalize_path, LOADER_EXTRA_PARTS, target_root_for, PathBuf, PackageReport, BTreeSet, is_same_source_root, is_option_selected, loader_folder_children, ReadmeAction};

pub(super) fn is_options_payload_variants(option_groups: &[String], source: &str) -> bool
{
    return option_paths_under(option_groups, source).iter().any(|option| {
        // A game's own words only name ways to install, which are not asked for here.
        matches!(
            variant_family_key(file_name(option), &[]).as_deref(),
            Some("version" | "resolution" | "quality")
        )
    });
}

pub(super) fn decomposed_destination(
    split: DecomposedChild<'_>,
    fallback_kind: TargetKind,
    fallback_target: &Path,
    context: &PlanBuildContext<'_>,
) -> DecomposedDestination
{
    let child = split.child;
    if is_runtime_layer_file(Path::new(child))
    {
        return DecomposedDestination {
            kind: TargetKind::BOOTSTRAP,
            target: context.options.game_root.clone(),
        };
    }
    let parts: Vec<&str> = child.split('/').collect();
    let Some(index) = parts
        .iter()
        .position(|part| crate::declared_names::is_loader_folder_word(part))
    else
    {
        let relative = path_below_source(child, split.source);
        let is_file = context
            .report
            .entries
            .iter()
            .any(|entry| !entry.is_dir && normalize_path(&entry.path).eq_ignore_ascii_case(child));
        let is_option = context
            .report
            .option_groups
            .iter()
            .any(|option| normalize_path(option).eq_ignore_ascii_case(child));
        let kept = if is_option
        {
            ""
        }
        else if is_file
        {
            relative.rsplit_once('/').map(|(folder, _)| folder).unwrap_or("")
        }
        else
        {
            relative.as_str()
        };
        let target = if kept.is_empty()
        {
            fallback_target.to_path_buf()
        }
        else
        {
            fallback_target.join(kept)
        };
        return DecomposedDestination { kind: fallback_kind, target };
    };
    // Past the loader folder and the mod folder it names; a child that stops
    // short of them has nothing below.
    let rest = index
        .checked_add(LOADER_EXTRA_PARTS)
        .and_then(|start| parts.get(start..))
        .map_or_default(|rest| rest.join("/"));
    let loader_kind = context
        .placement
        .loader_destination_kind()
        .unwrap_or(TargetKind::DIRECT_MANAGED);
    let loader = target_root_for(
        context.placement,
        &loader_kind,
        context.package_id,
    );
    let target = if rest.is_empty() {
        loader
    } else {
        loader.join(rest)
    };
    let kind = context.placement.resolve_target_kind(loader_kind);
    return DecomposedDestination { kind, target };
}

/// Whether a source is the package itself (`.`), which holds every path.
pub(super) fn is_package_root(source: &str) -> bool
{
    let source = normalize_path(source);
    return source.is_empty() || source == ".";
}

pub(super) fn option_paths_under(option_groups: &[String], source: &str) -> Vec<String>
{
    let root = is_package_root(source);
    let source = normalize_path(source).to_ascii_lowercase();
    let prefix = format!("{source}/");
    return option_groups
        .iter()
        .map(|option| normalize_path(option).to_ascii_lowercase())
        .filter(|option| root || option.starts_with(&prefix))
        .collect();
}

/// One root split off a payload (`source`) that holds option folders.
pub(super) struct DecomposedChild<'a>
{
    pub(super) child: &'a str,
    pub(super) source: &'a str,
}

/// Where a root split off a payload installs. A child inside a literal
/// `modloader/<name>/` tree keeps its structure under the package loader root.
/// A selected option folder's contents land in the payload's own target (an
/// option replaces what the payload would put there). Any other child lands
/// where the whole payload would have put it: a subfolder at its own path
/// below the payload's target, a file in the folder that holds it.
pub(super) struct DecomposedDestination
{
    pub(super) kind: TargetKind,
    pub(super) target: PathBuf,
}

/// `child`'s path below `source` (the whole path below the package root).
pub(super) fn path_below_source(child: &str, source: &str) -> String
{
    let child = normalize_path(child);
    if is_package_root(source)
    {
        return child;
    }
    let source = normalize_path(source);
    return match child.get(..source.len())
    {
        Some(head) if head.eq_ignore_ascii_case(&source) => {
            child[source.len()..].trim_start_matches('/').to_string()
        }
        _ => child,
    };
}

/// Install roots for a payload that contains option folders: its non-option
/// subtrees and files, plus only the selected option folders.
pub(super) fn decomposed_option_sources(
    report: &PackageReport,
    source: &str,
    includes: &BTreeSet<String>,
    option_groups: &[String],
) -> Vec<String>
{
    let options = option_paths_under(option_groups, source);
    let root = is_package_root(source);
    let source = normalize_path(source);
    if options.is_empty()
    {
        return vec![source];
    }
    // The package root's children are its top-level entries.
    let source_parts: Vec<&str> = if root { Vec::new() } else { source.split('/').collect() };
    let mut children: BTreeSet<String> = BTreeSet::new();
    let mut direct_files: BTreeSet<String> = BTreeSet::new();
    for entry in report.entries.iter()
    {
        let path = normalize_path(&entry.path);
        let parts: Vec<&str> = path.split('/').collect();
        // The source's parts and the one child part beneath them.
        let Some(child_parts) = parts.get(..=source_parts.len()) else
        {
            continue;
        };
        let under = child_parts
            .iter()
            .zip(&source_parts)
            .all(|(left, right)| left.eq_ignore_ascii_case(right));
        if !under
        {
            continue;
        }
        let child = child_parts.join("/");
        if parts.len() == child_parts.len() && !entry.is_dir
        {
            direct_files.insert(child.clone());
        }
        children.insert(child);
    }
    let mut roots = Vec::new();
    for child in children
    {
        let is_dir = !direct_files.contains(&child);
        let lower = child.to_ascii_lowercase();
        if options.contains(&lower)
        {
            // A selected option with a candidate of its own is planned from
            // that candidate, routed by what it holds; as a part of this
            // payload as well, it was planned twice, the second time at the
            // payload's target.
            let own_candidate = report
                .install_candidates
                .iter()
                .any(|candidate| is_same_source_root(&candidate.source_root, &child));
            if is_option_selected(includes, &child, option_groups) && !own_candidate
            {
                roots.push(child);
            }
            continue;
        }
        let contains_option = options.iter().any(|option| option.starts_with(&format!("{lower}/")));
        if contains_option
        {
            let decomposed_option_sources_value = decomposed_option_sources(report, &child, includes, option_groups);
            roots.extend(decomposed_option_sources_value);
            continue;
        }
        // A literal `modloader/` folder holds named mod folders, each planned
        // as `modloader/<name>` is without an option: into the package's
        // loader folder.
        if is_dir && crate::declared_names::is_loader_folder_word(file_name(&lower))
        {
            let children = loader_folder_children(report, &child);
        roots.extend(children);
            continue;
        }
        let listed_file = report
            .entries
            .iter()
            .any(|entry| !entry.is_dir && normalize_path(&entry.path).eq_ignore_ascii_case(&child));
        // A child that has its own candidate is planned from that candidate;
        // folding it into the parent would override its kind (a loader proxy
        // beside an ASI must stay a bootstrap file).
        let separate_candidate = report
            .install_candidates
            .iter()
            .any(|candidate| is_same_source_root(&candidate.source_root, &child));
        let named_by_readme = report.readme_instructions.iter().any(|instruction| {
            matches!(
                instruction.action,
                ReadmeAction::Copy | ReadmeAction::ConditionalCopy
            ) && instruction
                .source
                .as_deref()
                .is_some_and(|source| normalize_path(source).eq_ignore_ascii_case(&child))
        });
        let installable_child = is_dir || listed_file;
        let unplanned_child = !separate_candidate && !named_by_readme;
        if installable_child && unplanned_child
        {
            roots.push(child);
        }
    }
    return roots;
}
