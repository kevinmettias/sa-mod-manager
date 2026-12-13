
/// `child`'s path below `source` (the whole path below the package root).
fn path_below_source(child: &str, source: &str) -> String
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

/// Route a selected option variant to the destination of the tree it variants.
/// The operation keeps its notes and file stats; only the landing place changes.
fn retarget_option_overlays(operations: &mut [InstallOperation], report: &PackageReport)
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
    for small in (0..operations.len()).filter(|small| option_sources[*small])
    {
        let Some((large, target)) = overlay_destination(small, operations, &paths, report) else {
            continue;
        };
        if target != operations[small].target_root
        {
            changes.push((small, large, target));
        }
    }
    for (small, large, target) in changes
    {
        operations[small].target_root = target;
        operations[small].target_kind = operations[large].target_kind;
        operations[small].notes.push(format!(
            "overlay of `{}`: the same file names land in its ModLoader folder",
            operations[large].source_root
        ));
    }
}

/// Whether an operation's source is one of the package's option groups (or
/// lives inside one). The selected option is the variant, whatever its root's
/// own optional flag says.
fn is_source_option_group(report: &PackageReport, source: &str) -> bool
{
    let source = normalize_path(source);
    return report.option_groups.iter().any(|option| {
        let option = normalize_path(option);
        !option.is_empty() && (source == option || source.starts_with(&format!("{option}/")))
    });
}

/// The operation a selected option overlays and where its files then land:
/// that tree's ModLoader folder, or the folder inside it the option mirrors.
fn overlay_destination(
    small: usize,
    operations: &[InstallOperation],
    paths: &[BTreeSet<String>],
    report: &PackageReport,
) -> Option<(usize, PathBuf)>
{
    for large in (0..operations.len()).filter(|large| *large != small)
    {
        let same_target = operations[small].target_root == operations[large].target_root;
        let overlay = !same_target && is_option_overlay(&paths[small], &operations[large], &paths[large]);
        if overlay
        {
            return Some((large, operations[large].target_root.clone()));
        }
        // The tree can mirror the option one folder down: a readme names a
        // `modloader` folder whole (`Pack/car.txd`) while the option's own
        // `modloader/Pack` installs its contents (`car.txd`). Landing beside
        // the file it replaces, the option's copy would leave ModLoader two of
        // it in one mod folder.
        if let Some(child) = overlay_child_folder(&paths[small], &operations[large], &paths[large])
        {
            let spelled = packaged_child_name(report, &operations[large].source_root, &child);
            return Some((large, operations[large].target_root.join(spelled)));
        }
    }
    return None;
}

/// Whether `small` is a selected option variant of `large`: it ships a strict
/// subset of the larger root's relative file names (same names, same places
/// inside their source folders) but was routed to a different destination.
/// A ModLoader container is the usual case — `(settings)/Dense/MixSets.ini`
/// belongs beside `MixSets/MixSets.asi`, not at the game root.
fn is_option_overlay(
    small_paths: &BTreeSet<String>,
    large: &InstallOperation,
    large_paths: &BTreeSet<String>,
) -> bool
{
    if small_paths.is_empty()
    {
        return false;
    }
    if large.target_kind != TargetKind::ModLoader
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
fn overlay_child_folder(
    small_paths: &BTreeSet<String>,
    large: &InstallOperation,
    large_paths: &BTreeSet<String>,
) -> Option<String>
{
    if small_paths.is_empty() || large.target_kind != TargetKind::ModLoader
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
fn packaged_child_name(report: &PackageReport, source: &str, lower: &str) -> String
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

/// Files under the author's folder that no operation installs: the sentence
/// still places them, while the specific roots keep their own destinations.
struct ResidualReadmeRequest<'a>
{
    source: &'a str,
    target_kind: TargetKind,
    target_root: &'a Path,
    notes: &'a [String],
    optional: bool,
}

fn residual_readme_operations(
    context: &PlanReadmeContext<'_>,
    operations: &[InstallOperation],
    request: ResidualReadmeRequest<'_>,
) -> Vec<InstallOperation>
{
    let mut rescued = Vec::new();
    for entry in context.report.entries.iter().filter(|entry| !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        if !is_path_under_folder(&path, request.source)
            || is_documentation_file_name(file_name(&path))
        {
            continue;
        }
        let covered = operations.iter().any(|operation| {
            let root = normalize_path(&operation.source_root);
            return root == "." || root == path || path.starts_with(&(root.clone() + "/"));
        });
        if covered
        {
            continue;
        }
        let stats = context.index.stats(&path);
        rescued.push(InstallOperation {
            source_root: path,
            target_kind: request.target_kind,
            target_root: request.target_root.to_path_buf(),
            file_count: stats.file_count,
            total_bytes: stats.total_bytes,
            notes: request.notes.to_vec(),
            optional: request.optional,
        });
    }
    return rescued;
}

/// The game directories a package's coarse root carried but the readme did
/// not name: when the readme refines a whole-package root into specific
/// folders, the unmentioned `text/` (or `audio/`, …) still belongs in the game
/// tree, mirrored under the same destination as the refined folders.
fn remainder_game_directory_operations(
    context: &PlanReadmeContext<'_>,
    operations: &[InstallOperation],
    dropped: &[usize],
    readme_source: &str,
) -> Vec<InstallOperation>
{
    let mut created = Vec::new();
    for index in dropped
    {
        let coarse = &operations[*index];
        // Only a loader sandbox mirrors unmentioned game directories; a
        // loose-placement tree may be archive content that belongs to an
        // external tool step.
        if coarse.target_kind != TargetKind::ModLoader
        {
            continue;
        }
        let coarse_source = normalize_path(&coarse.source_root);
        let mut tops: BTreeSet<String> = BTreeSet::new();
        for entry in context.report.entries.iter().filter(|entry| !entry.is_dir)
        {
            let path = normalize_path(&entry.path);
            let under_coarse = coarse_source == "."
                || is_path_under_folder(&path, &coarse_source);
            if !under_coarse
            {
                continue;
            }
            let relative = if coarse_source == "."
            {
                path.clone()
            }
            else
            {
                path.strip_prefix(&(coarse_source.clone() + "/"))
                    .unwrap_or(&path)
                    .to_string()
            };
            let Some(top) = relative.split('/').next() else
            {
                continue;
            };
            let is_root_file = relative == top;
            let is_game_directory = is_game_directory_name(top);
            let named_by_readme = is_path_under_folder(&path, readme_source);
            let keep_top = is_game_directory && !named_by_readme && !is_root_file;
            if !keep_top
            {
                continue;
            }
            tops.insert(top.to_string());
        }
        for top in tops
        {
            let source = if coarse_source == "."
            {
                top.clone()
            }
            else
            {
                format!("{coarse_source}/{top}")
            };
            let covered = operations.iter().enumerate().any(|(other_index, operation)| {
                if dropped.contains(&other_index)
                {
                    return false;
                }
                let root = normalize_path(&operation.source_root);
                return root == source
                    || root == "."
                    || source.starts_with(&(root.clone() + "/"))
                    || root.starts_with(&(source.clone() + "/"));
            });
            if covered
            {
                continue;
            }
            let stats = context.index.stats(&source);
            if stats.file_count == 0
            {
                continue;
            }
            created.push(InstallOperation {
                source_root: source,
                target_kind: coarse.target_kind,
                target_root: coarse.target_root.join(&top),
                file_count: stats.file_count,
                total_bytes: stats.total_bytes,
                notes: vec![
                    "game directory beside the readme's named folders".to_string(),
                ],
                optional: false,
            });
        }
    }
    return created;
}

const GAME_DIRECTORIES: [&str; 8] =
    ["data", "models", "text", "anim", "audio", "movies", "scripts", "txd"];
fn is_game_directory_name(name: &str) -> bool
{
    return GAME_DIRECTORIES
        .iter()
        .any(|directory| directory.eq_ignore_ascii_case(name));
}

/// Install roots for a payload that contains option folders: its non-option
/// subtrees and files, plus only the selected option folders.
fn decomposed_option_sources(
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
        let under = parts.len() > source_parts.len()
            && parts[..source_parts.len()]
                .iter()
                .zip(&source_parts)
                .all(|(left, right)| left.eq_ignore_ascii_case(right));
        if !under
        {
            continue;
        }
        let child = parts[..source_parts.len() + 1].join("/");
        if parts.len() == source_parts.len() + 1 && !entry.is_dir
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
        if is_dir && file_name(&lower) == "modloader"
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
