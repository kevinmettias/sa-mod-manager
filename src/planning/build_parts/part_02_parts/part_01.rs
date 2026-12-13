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
    if is_excluded_path(&source, &context.options.excludes)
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


fn is_source_inside_option(option_groups: &[String], source: &str) -> bool
{
    let source = normalize_path(source).to_ascii_lowercase();
    return option_groups.iter().any(|option| {
        let option = normalize_path(option).to_ascii_lowercase();
        source == option || source.starts_with(&(option + "/"))
    });
}

fn is_options_payload_variants(option_groups: &[String], source: &str) -> bool
{
    return option_paths_under(option_groups, source).iter().any(|option| {
        matches!(
            variant_family_key(file_name(option)).as_deref(),
            Some("version" | "resolution" | "quality")
        )
    });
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
    // Past the loader folder and the mod folder it names; a child that stops
    // short of them has nothing below.
    let rest = parts
        .get(index + LOADER_EXTRA_PARTS..)
        .map(|rest| rest.join("/"))
        .unwrap_or_default();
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

/// The entries directly inside a literal `modloader/` folder of the package.
fn loader_folder_children(report: &PackageReport, folder: &str) -> Vec<String>
{
    let prefix = format!("{}/", folder.to_ascii_lowercase());
    let depth = folder.split('/').count();
    let mut children: BTreeMap<String, String> = BTreeMap::new();
    for entry in &report.entries
    {
        let path = normalize_path(&entry.path);
        if !path.to_ascii_lowercase().starts_with(&prefix)
        {
            continue;
        }
        let child = path.split('/').take(depth + 1).collect::<Vec<_>>().join("/");
        children.entry(child.to_ascii_lowercase()).or_insert(child);
    }
    return children.into_values().collect();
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
