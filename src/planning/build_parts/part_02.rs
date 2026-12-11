/// A ModLoader target carries two extra path parts beyond its source.
const LOADER_EXTRA_PARTS: usize = 2;

fn target_order(kind: &TargetKind) -> u8
{
    return match kind
    {
        TargetKind::Bootstrap => 0,
        TargetKind::ModLoader => 1,
        // CLEO scripts, then their modules/plugins/text/saves on top, before ASI.
        TargetKind::Cleo => TARGET_ORDER_CLEO,
        TargetKind::CleoModules => TARGET_ORDER_CLEO_MODULES,
        TargetKind::CleoPlugin => TARGET_ORDER_CLEO_PLUGIN,
        TargetKind::CleoText => TARGET_ORDER_CLEO_TEXT,
        TargetKind::CleoSaves => TARGET_ORDER_CLEO_SAVES,
        TargetKind::Scripts => TARGET_ORDER_SCRIPTS,
        TargetKind::Asi => TARGET_ORDER_ASI,
        TargetKind::DirectManaged => TARGET_ORDER_DIRECT_MANAGED,
    };
}

/// A copy whose payload sits entirely under its own `modloader/<name>/` tree
/// installs that named folder into the loader package; keeping the container
/// would nest a second `modloader/` level. The same applies when the source
/// folder itself is a loader container ("modloader", "to modloader") holding
/// one named folder.
fn collapse_modloader_source(report: &PackageReport, game_root: &Path, source: &str) -> String
{
    if plan_adapter(game_root) != GameAdapterId::GtaSa
    {
        return source.to_string();
    }
    let source = normalize_path(source);
    let source_parts: Vec<&str> = source.split('/').collect();
    let mut child_names: BTreeSet<String> = BTreeSet::new();
    let mut loader_names: BTreeSet<String> = BTreeSet::new();
    let mut directories: BTreeSet<String> = BTreeSet::new();
    let mut files = 0;
    let mut loader_covered = 0;
    let mut direct_file = false;
    for entry in report.entries.iter()
    {
        let path = normalize_path(&entry.path);
        let parts: Vec<&str> = path.split('/').collect();
        let under_source = parts.len() > source_parts.len()
            && parts[..source_parts.len()]
                .iter()
                .zip(&source_parts)
                .all(|(left, right)| left.eq_ignore_ascii_case(right));
        if !under_source
        {
            continue;
        }
        if entry.is_dir
        {
            directories.insert(parts[source_parts.len()].to_string());
            continue;
        }
        files += 1;
        if parts.len() == source_parts.len() + 1
        {
            direct_file = true;
            continue;
        }
        child_names.insert(parts[source_parts.len()].to_string());
        let loader_segment = parts[source_parts.len()].eq_ignore_ascii_case("modloader");
        if loader_segment && parts.len() > source_parts.len() + LOADER_EXTRA_PARTS
        {
            loader_names.insert(parts[source_parts.len() + 1].to_string());
            loader_covered += 1;
        }
    }
    if files == 0
    {
        return source;
    }
    if loader_names.len() == 1 && loader_covered == files
    {
        return format!(
            "{source}/modloader/{}",
            loader_names.into_iter().next().unwrap_or_default()
        );
    }
    let lower_source = source.to_ascii_lowercase();
    let source_name = file_name(&lower_source);
    // The source's own name, not an ancestor segment: `modloader/My Mod` is
    // content inside the loader tree, not a loader container.
    let named_source = source_name.contains("modloader") && source_name != "modloader";
    let single_named_child = named_source && child_names.len() == 1 && !direct_file;
    if single_named_child
    {
        let name = child_names.into_iter().next().unwrap_or_default();
        if directories.contains(&name)
        {
            return format!("{source}/{name}");
        }
    }
    return source;
}

fn push_plan_operation(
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
    let source = collapse_modloader_source(context.report, &context.options.game_root, &source);
    if context.options.excludes.contains(&source)
    {
        return;
    }
    let target_kind = target_kind(candidate);
    let target_root = if candidate.target_strategy == "loader root"
    {
        // The loader distribution's own tree installs into the game's loader
        // folder; sandboxing it would hide its plugins from the loader.
        context.options.game_root.join("modloader")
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
        adapter_overlay_target(&context.options.game_root, overlay_source)
            .or_else(|| {
                if target_kind == TargetKind::ModLoader
                {
                    adapter_unknown_folder_target(&context.options.game_root, &source, candidate)
                }
                else
                {
                    None
                }
            })
            .unwrap_or_else(|| {
                target_root_for(
                    &target_kind,
                    &context.options.game_root,
                    context.package_id,
                )
            })
    };
    let target_kind = honest_target_kind(target_kind, &target_root, &context.options.game_root);
    let option_groups = &context.report.option_groups;
    let inside_option = source_is_inside_option(option_groups, &source);
    if inside_option && !option_selected(&context.options.includes, &source, option_groups)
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
        let roots = if options_are_payload_variants(option_groups, &source)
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
                target_kind,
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


/// Whether a source is the package itself (`.`), which holds every path.
fn is_package_root(source: &str) -> bool
{
    let source = normalize_path(source);
    return source.is_empty() || source == ".";
}

fn option_paths_under(option_groups: &[String], source: &str) -> Vec<String>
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

fn source_is_inside_option(option_groups: &[String], source: &str) -> bool
{
    let source = normalize_path(source).to_ascii_lowercase();
    return option_groups.iter().any(|option| {
        let option = normalize_path(option).to_ascii_lowercase();
        source == option || source.starts_with(&(option + "/"))
    });
}

fn options_are_payload_variants(option_groups: &[String], source: &str) -> bool
{
    return option_paths_under(option_groups, source).iter().any(|option| {
        matches!(
            variant_family_key(file_name(option)).as_deref(),
            Some("version" | "resolution" | "quality")
        )
    });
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
            if option_selected(includes, &child, option_groups)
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
            .any(|candidate| same_source_root(&candidate.source_root, &child));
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


/// One root split off a payload (`source`) that holds option folders.
struct DecomposedChild<'a>
{
    child: &'a str,
    source: &'a str,
}

/// Where a root split off a payload installs. A child inside a literal
/// `modloader/<name>/` tree keeps its structure under the package loader root.
/// A selected option folder's contents land in the payload's own target (an
/// option replaces what the payload would put there). Any other child lands
/// where the whole payload would have put it: a subfolder at its own path
/// below the payload's target, a file in the folder that holds it.
struct DecomposedDestination
{
    kind: TargetKind,
    target: PathBuf,
}

fn decomposed_destination(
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
            kind: TargetKind::Bootstrap,
            target: context.options.game_root.clone(),
        };
    }
    let parts: Vec<&str> = child.split('/').collect();
    let Some(index) = parts.iter().position(|part| part.eq_ignore_ascii_case("modloader")) else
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
    let rest = parts[index + LOADER_EXTRA_PARTS..].join("/");
    let loader = target_root_for(
        &TargetKind::ModLoader,
        &context.options.game_root,
        context.package_id,
    );
    let target = if rest.is_empty() {
        loader
    } else {
        loader.join(rest)
    };
    let kind = honest_target_kind(TargetKind::ModLoader, &target, &context.options.game_root);
    return DecomposedDestination { kind, target };
}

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

/// Whether an operation's source is one of the package's option groups (or
/// lives inside one). The selected option is the variant, whatever its root's
/// own optional flag says.
fn source_is_option_group(report: &PackageReport, source: &str) -> bool
{
    let source = normalize_path(source);
    return report.option_groups.iter().any(|option| {
        let option = normalize_path(option);
        !option.is_empty() && (source == option || source.starts_with(&format!("{option}/")))
    });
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
        .map(|operation| source_is_option_group(report, &operation.source_root))
        .collect();
    let mut changes: Vec<(usize, usize)> = Vec::new();
    for small in 0..operations.len()
    {
        if !option_sources[small]
        {
            continue;
        }
        for large in 0..operations.len()
        {
            let same_target = operations[small].target_root == operations[large].target_root;
            let overlay = !same_target
                && is_option_overlay(&paths[small], &operations[large], &paths[large]);
            if overlay
            {
                changes.push((small, large));
                break;
            }
        }
    }
    for (small, large) in changes
    {
        operations[small].target_root = operations[large].target_root.clone();
        operations[small].target_kind = operations[large].target_kind;
        operations[small].notes.push(format!(
            "overlay of `{}`: the same file names land in its ModLoader folder",
            operations[large].source_root
        ));
    }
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
        if !path_is_under_folder(&path, request.source)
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

fn is_game_directory_name(name: &str) -> bool
{
    const GAME_DIRECTORIES: [&str; 8] =
        ["data", "models", "text", "anim", "audio", "movies", "scripts", "txd"];
    return GAME_DIRECTORIES
        .iter()
        .any(|directory| directory.eq_ignore_ascii_case(name));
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
                || path_is_under_folder(&path, &coarse_source);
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
            let named_by_readme = path_is_under_folder(&path, readme_source);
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

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the decomposed operations under judgment are what these name.
    const SAMPLE_COUNT: usize = 2;
    const SAMPLE_SIZE: u64 = 2;

    #[test] // literal: allow test fixture value is the specimen under judgment
    fn modloader_kind_requires_a_modloader_target()
    {
        // literal: allow test fixture value is the specimen under judgment
        let game = Path::new("/game"); // literal: allow test fixture value is the specimen under judgment
        assert_eq!(
            honest_target_kind(TargetKind::ModLoader, &game.join("modloader/Pack"), game),
            TargetKind::ModLoader
        );
        assert_eq!(
            honest_target_kind(TargetKind::ModLoader, &game.join("update/common"), game),
            TargetKind::DirectManaged
        );
        assert_eq!(
            honest_target_kind(TargetKind::Asi, &game.join("plugins"), game),
            TargetKind::Asi
        );
    }

    #[test] // literal: allow test fixture value is the specimen under judgment
    fn cleo_components_route_to_their_own_folders()
    {
        // literal: allow test fixture value is the specimen under judgment
        let game = Path::new("/game"); // literal: allow test fixture value is the specimen under judgment
        let cases = [
            // literal: allow test fixture value is the specimen under judgment
            (Component::Cleo, game.join("CLEO")), // literal: allow test fixture value is the specimen under judgment
            (Component::CleoText, game.join("CLEO").join("cleo_text")),
            (
                Component::CleoPlugin,
                game.join("CLEO").join("cleo_plugins"), // literal: allow test fixture value is the specimen under judgment
            ), // literal: allow test fixture value is the specimen under judgment
            (
                // literal: allow test fixture value is the specimen under judgment
                Component::CleoModules,
                game.join("CLEO").join("cleo_modules"), // literal: allow test fixture value is the specimen under judgment
            ),
            (Component::CleoSaves, game.join("CLEO").join("cleo_saves")),
        ];
        for (component, expected) in cases
        {
            let kind = target_kind(&candidate_with(component));
            assert_eq!(target_root_for(&kind, game, "pkg"), expected);
        }
    }

    fn operation(kind: TargetKind, target: &str, files: usize) -> InstallOperation
    {
        return InstallOperation {
            source_root: "Pack".to_string(),
            target_kind: kind,
            target_root: PathBuf::from(target),
            file_count: files,
            total_bytes: files as u64,
            notes: Vec::new(),
            optional: true,
        };
    }

    #[test]
    fn an_option_variant_is_retargeted_onto_the_modloader_tree_it_variants()
    {
        let small: BTreeSet<String> = ["MixSets.ini".to_string()].into();
        let large: BTreeSet<String> =
            ["MixSets.asi".to_string(), "MixSets.ini".to_string()].into();
        let tree = operation(TargetKind::ModLoader, "/game/modloader/100_pkg", SAMPLE_COUNT);
        assert!(
            is_option_overlay(&small, &tree, &large),
            "a one-file settings variant overlays the tree that ships the same file name"
        );
        assert!(
            !is_option_overlay(&large, &tree, &large),
            "equal file sets are alternatives, not an overlay of one another"
        );
        let direct = operation(TargetKind::DirectManaged, "/game", SAMPLE_COUNT);
        assert!(
            !is_option_overlay(&small, &direct, &large),
            "only a ModLoader tree owns the overlay destination"
        );
    }

    #[test]
    fn wrapper_shape_strips_the_single_top_folder()
    {
        let entries = vec![
            PackageEntry {
                path: "SomeMod/CLEO/a.cs".to_string(),
                size: 1,
                is_dir: false,
            },
            PackageEntry {
                path: "SomeMod/CLEO/b.cs".to_string(),
                size: SAMPLE_SIZE,
                is_dir: false,
            },
        ];
        assert_eq!(
            wrapper_stripped_source(".".to_string(), Some(PackageShape::WrapperFolder), &entries),
            "SomeMod"
        );
        // A non-wrapper shape or an explicit inner source is left unchanged.
        assert_eq!(
            wrapper_stripped_source(".".to_string(), Some(PackageShape::Mixed), &entries),
            "."
        );
        assert_eq!(
            wrapper_stripped_source("SomeMod".to_string(), Some(PackageShape::WrapperFolder), &entries),
            "SomeMod"
        );
        // A package-root file means there is no single wrapper to strip.
        let mut with_root_file = entries;
        with_root_file.push(PackageEntry {
            path: "loose.txt".to_string(),
            size: 1,
            is_dir: false,
        });
        assert_eq!(
            wrapper_stripped_source(".".to_string(), Some(PackageShape::WrapperFolder), &with_root_file),
            "."
        );
    }

    #[test]
    fn gta_iv_targets_route_plugins_scripts_and_overlays()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-iv-targets-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("the test fixture is created before this assertion reads it");
        fs::write(root.join("GTAIV.exe"), b"exe").expect("the test fixture is created before this assertion reads it");
        let game = root.clone();

        assert_eq!(target_root_for(&TargetKind::Asi, &game, "pkg"), game.join("plugins"));
        assert_eq!(target_root_for(&TargetKind::Cleo, &game, "pkg"), game.join("scripts"));
        assert_eq!(target_root_for(&TargetKind::Scripts, &game, "pkg"), game.join("scripts"));
        assert_eq!(target_root_for(&TargetKind::Bootstrap, &game, "pkg"), game);
        assert_eq!(
            GameAdapterId::GtaIv.overlay_target(&game, "update/pc"),
            Some(game.join("update").join("pc"))
        );
        assert_eq!(
            GameAdapterId::GtaIv.overlay_target(&game, "update"),
            Some(game.join("update"))
        );
        assert_eq!(GameAdapterId::GtaIv.overlay_target(&game, "plugins"), Some(game.join("plugins")));
        assert_eq!(GameAdapterId::GtaIv.overlay_target(&game, "docs"), None);
        // Wrapper prefixes do not hide the game tree.
        assert_eq!(
            GameAdapterId::GtaIv.overlay_target(&game, "Some Mod/Main Files/common"),
            Some(game.join("common"))
        );
        // Install-container aliases are stripped, not nested.
        assert_eq!(
            GameAdapterId::GtaIv.overlay_target(&game, "GTAIV/pc"),
            Some(game.join("pc"))
        );
        assert_eq!(
            GameAdapterId::GtaIv.overlay_target(&game, "EFLC/TBoGT/common"),
            Some(game.join("TBoGT").join("common"))
        );
        assert_eq!(
            GameAdapterId::GtaIv.overlay_target(&game, "Responsive Plus/IV/common"),
            Some(game.join("common"))
        );

        // ScriptHookDotNet scripts are classified as script-folder content.
        let mut components = BTreeSet::new();
        classify_component("MyScript.net.dll", &mut components);
        assert!(components.contains(&Component::Scripts));

        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    fn candidate_with(component: Component) -> InstallCandidate
    {
        return InstallCandidate {
            source_root: "pkg".to_string(),
            target_strategy: "CLEO".to_string(),
            file_count: 1,
            total_bytes: 1,
            component_paths: BTreeSet::from([component]),
            notes: BTreeSet::new(),
            file_paths: vec!["pkg/file".to_string()],
        };
    }

    #[test]
    fn source_stats_index_matches_exact_and_prefix_but_not_lookalikes()
    {
        let index = index_of(&[
            ("data", TEST_ARCHIVE_BYTES),
            ("data.bak", TEST_LOOKALIKE_BYTES), // lookalike: sorts between "data" and "data/" but must not match
            ("data/handling.cfg", TEST_HANDLING_BYTES),
            ("data/anim/x", TEST_ANIM_BYTES),
            ("models/left.dff", TEST_MODEL_BYTES),
        ]);

        // exact ("data") + everything under "data/", excluding "data.bak"
        assert_eq!(
            index.stats("data"),
            SourceStats { file_count: EXPECTED_ARCHIVE_ENTRY_COUNT, total_bytes: EXPECTED_ARCHIVE_BYTES }
        );
        assert_eq!(index.stats("data/anim"), SourceStats { file_count: 1, total_bytes: TEST_ANIM_BYTES });
        assert_eq!(index.stats("models"), SourceStats { file_count: 1, total_bytes: TEST_MODEL_BYTES });
        assert_eq!(index.stats("missing"), SourceStats { file_count: 0, total_bytes: 0 });
        assert_eq!(
            index.stats("."),
            SourceStats { file_count: EXPECTED_ROOT_ENTRY_COUNT, total_bytes: EXPECTED_ROOT_BYTES }
        );
    }

    #[test]
    fn source_overlap_is_segment_aware_and_root_covers_everything()
    {
        assert!(sources_overlap("modloader", "modloader/.data"));
        assert!(sources_overlap("modloader/.data", "modloader"));
        assert!(sources_overlap(".", "CLEO"));
        assert!(sources_overlap("CLEO", "CLEO"));
        assert!(!sources_overlap("CLEO", "CLEOPlus"));
        assert!(!sources_overlap("modloader", "modloader2"));
    }

    #[test]
    fn dedupe_operations_collapses_identical_roots_but_keeps_distinct_targets()
    {
        let game = Path::new("/game");
        let mut operations = vec![
            test_operation("modloader", game.join("modloader"), TargetKind::ModLoader),
            test_operation("modloader", game.join("modloader"), TargetKind::ModLoader),
            test_operation("CLEO", game.join("CLEO"), TargetKind::Cleo),
        ];
        dedupe_operations(&mut operations);
        assert_eq!(operations.len(), SAMPLE_COUNT);
        assert_eq!(operations[0].source_root, "modloader");
        assert_eq!(operations[1].target_kind, TargetKind::Cleo);
    }

    #[test]
    fn option_detection_matches_path_segments_not_file_names()
    {
        assert!(!is_optional_source("ExtendedCameraSettings.asi", &[]));
        assert!(!is_optional_source("Extras/trainer.exe", &[]));
        assert!(is_optional_source("Optional/extra.dll", &[]));
        assert!(is_optional_source("Bonus/content", &[]));
        assert!(is_optional_source("720p", &["720p".to_string()]));
    }

    #[test]
    fn payloads_with_runtime_files_are_bootstrap_roots()
    {
        let mut loader = candidate_with(Component::Asi);
        loader.file_paths = vec!["bin/dinput8.dll".to_string()];
        assert_eq!(target_kind(&loader), TargetKind::Bootstrap);

        let mut executable = candidate_with(Component::Asi);
        executable.file_paths = vec!["GTA5.exe".to_string()];
        assert_eq!(target_kind(&executable), TargetKind::Bootstrap);

        let ordinary = candidate_with(Component::Asi);
        assert_eq!(target_kind(&ordinary), TargetKind::Asi);
    }

    #[test]
    fn unnamed_gta_payload_folders_keep_their_name_under_the_game_root()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gtav-folder-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("the test fixture is created before this assertion reads it");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let mut folder = candidate_with(Component::ModLoaderContent);
        folder.source_root = "menyooStuff".to_string();
        folder.file_paths = vec!["menyooStuff/config.xml".to_string()];
        assert_eq!(
            adapter_unknown_folder_target(&root, "menyooStuff", &folder),
            Some(root.join("menyooStuff"))
        );

        let mut file = candidate_with(Component::Asi);
        file.source_root = "plugin.asi".to_string();
        file.file_paths = vec!["plugin.asi".to_string()];
        assert_eq!(
            adapter_unknown_folder_target(&root, "plugin.asi", &file),
            None
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn same_target_root_ignores_case_and_separator_spelling()
    {
        let game = Path::new("/game");
        assert!(same_target_root(
            &game.join("modloader").join("SomeMod"),
            &game.join("modloader\\someMod")
        ));
        assert!(!same_target_root(&game.join("modloader"), &game.join("CLEO")));
    }

    fn test_operation(source: &str, target: PathBuf, kind: TargetKind) -> InstallOperation
    {
        return InstallOperation {
            source_root: source.to_string(),
            target_kind: kind,
            target_root: target,
            file_count: 1,
            total_bytes: 1,
            notes: Vec::new(),
            optional: false,
        };
    }

    fn index_of(paths: &[(&str, u64)]) -> SourceStatsIndex
    {
        let mut entries: Vec<(String, u64)> = paths
            .iter()
            .map(|(path, size)| (normalize_path(path), *size))
            .collect();
        entries.sort_by(|left, right| left.0.cmp(&right.0));
        let total = SourceStats { file_count: entries.len(), total_bytes: entries.iter().map(|(_, size)| size).sum() };
        return SourceStatsIndex { entries, total };
    }
}
