//! Selected option variants routed onto the `modloader` tree they overlay, and every overlay copied after the tree it overlays.

use super::{InstallOperation, BTreeSet, is_same_target_root, PackageReport, PlanPlacement, SourceStatsIndex, PathBuf, normalize_path, TargetKind};

/// Within one destination, a smaller operation is an overlay (a settings
/// variant beside the full tree) and must copy after the larger one so its
/// files win. Readme operations and candidate operations are mixed here, so
/// this ordering is applied to the finished plan rather than to candidates.
pub(super) fn order_overlay_operations(operations: &mut [InstallOperation])
{
    // An option routed onto the tree it overlays copies after that tree, also
    // when it lands in a folder inside the tree's destination.
    let mut overlays: BTreeSet<String> = operations
        .iter()
        .filter(|operation| operation.notes.iter().any(|note| note.starts_with("overlay of `")))
        .map(|operation| operation.source_root.clone())
        .collect();
    for (index, operation) in operations.iter().enumerate()
    {
        for other in operations.iter().skip(index.saturating_add(1))
        {
            if !is_same_target_root(&operation.target_root, &other.target_root)
                || operation.file_count == other.file_count
            {
                continue;
            }
            let smaller = if operation.file_count < other.file_count
            {
                &operation.source_root
            }
            else
            {
                &other.source_root
            };
            overlays.insert(smaller.clone());
        }
    }
    if overlays.is_empty()
    {
        return;
    }
    operations.sort_by(|left, right| {
        let left_overlay = overlays.contains(&left.source_root);
        let right_overlay = overlays.contains(&right.source_root);
        return left_overlay.cmp(&right_overlay);
    });
}

/// Route a selected option variant to the destination of the tree it variants.
/// The operation keeps its notes and file stats; only the landing place changes.
pub(super) fn retarget_option_overlays(
    operations: &mut [InstallOperation],
    report: &PackageReport,
    placement: &PlanPlacement,
)
{
    let index = SourceStatsIndex::new(report);
    let paths: Vec<BTreeSet<String>> = operations
        .iter()
        .map(|operation| index.relative_paths(&operation.source_root))
        .collect();
    let option_sources: Vec<bool> = operations
        .iter()
        .map(|operation| is_source_option_group(report, &operation.source_root))
        .collect();
    let mut changes: Vec<(usize, usize, PathBuf)> = Vec::new();
    for ((small, operation), is_option) in operations.iter().enumerate().zip(&option_sources)
    {
        if !is_option
        {
            continue;
        }
        let Some((large, target)) = overlay_destination(small, operations, &paths, report, placement) else {
            continue;
        };
        if target != operation.target_root
        {
            changes.push((small, large, target));
        }
    }
    for (small, large, target) in changes
    {
        let Some(tree) = operations.get(large) else {
            continue;
        };
        let target_kind = tree.target_kind.clone();
        let note = format!(
            "overlay of `{}`: the same file names land in its ModLoader folder",
            tree.source_root
        );
        let Some(option) = operations.get_mut(small) else {
            continue;
        };
        option.target_root = target;
        option.target_kind = target_kind;
        option.notes.push(note);
    }
}

/// Whether an operation's source is one of the package's option groups (or
/// lives inside one). The selected option is the variant, whatever its root's
/// own optional flag says.
pub(super) fn is_source_option_group(report: &PackageReport, source: &str) -> bool
{
    let source = normalize_path(source);
    return report.option_groups.iter().any(|option| {
        let option = normalize_path(option);
        !option.is_empty() && (source == option || source.starts_with(&format!("{option}/")))
    });
}

/// The operation a selected option overlays and where its files then land:
/// that tree's ModLoader folder, or the folder inside it the option mirrors.
pub(super) fn overlay_destination(
    small: usize,
    operations: &[InstallOperation],
    paths: &[BTreeSet<String>],
    report: &PackageReport,
    placement: &PlanPlacement,
) -> Option<(usize, PathBuf)>
{
    let loader_kind = placement
        .loader_destination_kind()
        .unwrap_or(TargetKind::DIRECT_MANAGED);
    let option = operations.get(small)?;
    let option_paths = paths.get(small)?;
    for (large, (tree, tree_paths)) in operations.iter().zip(paths).enumerate()
    {
        if large == small
        {
            continue;
        }
        let same_target = option.target_root == tree.target_root;
        let overlay = !same_target
            && is_option_overlay(option_paths, tree, tree_paths, &loader_kind);
        if overlay
        {
            return Some((large, tree.target_root.clone()));
        }
        // The tree can mirror the option one folder down: a readme names a
        // `modloader` folder whole (`Pack/car.txd`) while the option's own
        // `modloader/Pack` installs its contents (`car.txd`). Landing beside
        // the file it replaces, the option's copy would leave ModLoader two of
        // it in one mod folder.
        if let Some(child) =
            overlay_child_folder(option_paths, tree, tree_paths, &loader_kind)
        {
            let spelled = packaged_child_name(report, &tree.source_root, &child);
            return Some((large, tree.target_root.join(spelled)));
        }
    }
    return None;
}

/// Whether `small` is a selected option variant of `large`: it ships a strict
/// subset of the larger root's relative file names (same names, same places
/// inside their source folders) but was routed to a different destination.
/// A ModLoader container is the usual case — `(settings)/Dense/MixSets.ini`
/// belongs beside `MixSets/MixSets.asi`, not at the game root.
pub(super) fn is_option_overlay(
    small_paths: &BTreeSet<String>,
    large: &InstallOperation,
    large_paths: &BTreeSet<String>,
    loader_kind: &TargetKind,
) -> bool
{
    if small_paths.is_empty()
    {
        return false;
    }
    if large.target_kind != *loader_kind
    {
        return false;
    }
    if large_paths.len() <= small_paths.len()
    {
        return false;
    }
    return small_paths.is_subset(large_paths);
}

/// The folder of a ModLoader tree whose files an option's files are a strict
/// subset of, when they mirror the tree one folder down rather than at its top.
pub(super) fn overlay_child_folder(
    small_paths: &BTreeSet<String>,
    large: &InstallOperation,
    large_paths: &BTreeSet<String>,
    loader_kind: &TargetKind,
) -> Option<String>
{
    if small_paths.is_empty() || large.target_kind != *loader_kind
    {
        return None;
    }
    let children: BTreeSet<&str> = large_paths
        .iter()
        .filter_map(|path| path.split_once('/').map(|(child, _)| child))
        .collect();
    return children
        .into_iter()
        .find(|child| {
            let prefix = format!("{child}/");
            let below: BTreeSet<String> = large_paths
                .iter()
                .filter_map(|path| path.strip_prefix(&prefix))
                .map(str::to_string)
                .collect();
            return below.len() > small_paths.len() && small_paths.is_subset(&below);
        })
        .map(str::to_string);
}

/// A folder directly under `source`, spelled as the package spells it; `lower`
/// is its case-folded name.
pub(super) fn packaged_child_name(report: &PackageReport, source: &str, lower: &str) -> String
{
    let prefix = format!("{}/", normalize_path(source).to_ascii_lowercase());
    return report
        .entries
        .iter()
        .find_map(|entry| {
            let path = normalize_path(&entry.path);
            let rest = path.get(prefix.len()..)?;
            let under = path.to_ascii_lowercase().starts_with(&prefix);
            let child = rest.split('/').next()?;
            return (under && child.eq_ignore_ascii_case(lower)).then(|| child.to_string());
        })
        .unwrap_or_else(|| lower.to_string());
}
