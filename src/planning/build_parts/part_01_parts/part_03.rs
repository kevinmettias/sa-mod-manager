
fn drop_refined_operations(
    operations: &mut Vec<InstallOperation>,
    warnings: &mut Vec<String>,
    refined: &[usize],
    relationship: &str,
)
{
    let mut kept = Vec::with_capacity(operations.len());
    for (index, operation) in std::mem::take(operations).into_iter().enumerate()
    {
        if refined.contains(&index)
        {
            warnings.push(format!(
                "readme instruction refines {} with {relationship}",
                operation.source_root
            ));
            continue;
        }
        kept.push(operation);
    }
    *operations = kept;
}

/// Runtime-layer files under a coarse root a readme refines away are never
/// copied by a run, but they must stay visible so `bootstrap-plan` can offer
/// them. Keep each as a bootstrap root at the game root.
fn runtime_files_left_by_refinement(
    context: &PlanReadmeContext<'_>,
    operations: &[InstallOperation],
    dropped: &[usize],
    kept: &str,
) -> Vec<InstallOperation>
{
    let mut rescued = Vec::new();
    for index in dropped
    {
        let dropped_source = normalize_path(&operations[*index].source_root);
        for entry in context.report.entries.iter().filter(|entry| !entry.is_dir)
        {
            let path = normalize_path(&entry.path);
            if !is_path_under_folder(&path, &dropped_source)
                || is_path_under_folder(&path, kept)
            {
                continue;
            }
            if !is_runtime_layer_file(Path::new(&path))
            {
                continue;
            }
            let stats = context.index.stats(&path);
            rescued.push(InstallOperation {
                source_root: path,
                target_kind: TargetKind::Bootstrap,
                target_root: context.options.game_root.clone(),
                file_count: stats.file_count,
                total_bytes: stats.total_bytes,
                notes: vec!["runtime-layer file (loads from the game root)".to_string()],
                optional: false,
            });
        }
    }
    return rescued;
}

fn is_same_source_root(left: &str, right: &str) -> bool
{
    let left = normalize_path(left).trim_end_matches('/').to_ascii_lowercase();
    let right = normalize_path(right).trim_end_matches('/').to_ascii_lowercase();
    return left == right;
}

/// True when `parent` names a folder that contains `child` and is not equal to
/// it. The package root (".") contains every other source.
fn is_strictly_contained_by_source(parent: &str, child: &str) -> bool
{
    let parent = normalize_path(parent).trim_end_matches('/').to_ascii_lowercase();
    let child = normalize_path(child).trim_end_matches('/').to_ascii_lowercase();
    if parent == child
    {
        return false;
    }
    if parent == "." || parent.is_empty()
    {
        return !child.is_empty() && child != ".";
    }
    return child.starts_with(&format!("{parent}/"));
}

fn is_same_target_root(left: &Path, right: &Path) -> bool
{
    let left = normalize_path(&left.display().to_string()).to_ascii_lowercase();
    let right = normalize_path(&right.display().to_string()).to_ascii_lowercase();
    return left == right;
}

/// Collapse operations that install the same source to the same place with
/// the same semantics. Several detection passes (and readme sentences) can
/// legitimately point at one root; only one copy should be planned for it.
fn dedupe_operations(operations: &mut Vec<InstallOperation>)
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

/// Per-source (file count, total bytes) over a package's file entries,
/// precomputed once and queried by prefix in O(log n + matches).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SourceStats
{
    file_count: usize,
    total_bytes: u64,
}

struct SourceStatsIndex
{
    /// Normalized file paths with sizes, sorted by path.
    entries: Vec<(String, u64)>,
    total: SourceStats,
}

impl SourceStatsIndex
{
        /// Every file under `source`, relative to it, for overlay detection.
    fn relative_paths(&self, source: &str) -> BTreeSet<String>
    {
        let source = normalize_path(source);
        let prefix = if source == "."
        {
            String::new()
        }
        else
        {
            format!("{source}/")
        };
        return self
            .entries
            .iter()
            .filter_map(|(path, _)| path.strip_prefix(&prefix))
            .filter(|relative| !relative.is_empty() && !is_documentation_file_name(relative))
            .map(str::to_string)
            .collect();
    }

    fn new(report: &PackageReport) -> Self
    {
        let mut entries: Vec<(String, u64)> = report
            .entries
            .iter()
            .filter(|entry| !entry.is_dir)
            .map(|entry| (normalize_path(&entry.path), entry.size))
            .collect();
        entries.sort_by(|left, right| left.0.cmp(&right.0));
        let total = SourceStats {
            file_count: entries.len(),
            total_bytes: entries.iter().map(|(_, size)| size).sum(),
        };
        return Self { entries, total };
    }

    fn stats(&self, source: &str) -> SourceStats
    {
        let source = normalize_path(source);
        if source == "."
        {
            return self.total;
        }
        let mut file_count = 0;
        let mut total_bytes = 0;
        // Exact match (a single file whose path equals the source).
        if let Ok(idx) = self
            .entries
            .binary_search_by(|(path, _)| path.as_str().cmp(&source))
        {
            file_count += 1;
            total_bytes += self.entries[idx].1;
        }
        // Files under `source/` form a contiguous sorted range.
        let prefix = format!("{source}/");
        let start = self
            .entries
            .partition_point(|(path, _)| path.as_str() < prefix.as_str());
        for (path, size) in &self.entries[start..]
        {
            if path.starts_with(&prefix)
            {
                file_count += 1;
                total_bytes += size;
            }
            else
            {
                break;
            }
        }
        return SourceStats {
            file_count,
            total_bytes,
        };
    }
}

fn add_candidate_operations(
    report: &PackageReport,
    options: &CommandOptions,
    package_id: &str,
    collections: &mut PlanBuildCollections,
)
{
    let mut context = PlanBuildContext {
        report,
        options,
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
fn wrapper_stripped_source(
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


fn common_top_folder(entries: &[PackageEntry]) -> Option<String>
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

fn push_split_operations(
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
    let target_root = adapter_overlay_target(&context.options.game_root, source)
        .unwrap_or_else(|| target_root_for(&target_kind, &context.options.game_root, context.package_id));
    let target_kind = honest_target_kind(target_kind, &target_root, &context.options.game_root);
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
            target_kind,
            target_root: target_root.clone(),
            file_count: stats.file_count,
            total_bytes: stats.total_bytes,
            notes,
            optional,
        });
    }
}

/// An operation whose target is not inside a `modloader/` tree is a direct
/// game-tree copy. GTA IV/V (and any adapter without ModLoader) route
/// game-tree payloads with the ModLoaderContent component; calling them
/// `modloader` would claim a runtime that does not exist.
fn honest_target_kind(kind: TargetKind, target_root: &Path, game_root: &Path) -> TargetKind
{
    if kind != TargetKind::ModLoader
    {
        return kind;
    }
    let Ok(relative) = target_root.strip_prefix(game_root) else {
        return kind;
    };
    let first = relative
        .components()
        .next()
        .map(|component| component.as_os_str().to_string_lossy().to_ascii_lowercase());
    let under_modloader = first.map(|first| first == "modloader").unwrap_or(false);
    return if under_modloader
    {
        kind
    }
    else
    {
        TargetKind::DirectManaged
    };
}

/// The caller's includes that select an option folder inside an optional
/// payload root (the payload is a choice; install only what was chosen).
fn selected_option_sources(source: &str, context: &PlanBuildContext<'_>) -> Vec<String>
{
    return context
        .options
        .includes
        .iter()
        .map(|include| normalize_path(include))
        .filter(|include| is_path_under_folder(include, source))
        .filter(|include| is_optional_source(include, &context.report.option_groups))
        .collect();
}

/// The coarse roots a readme sentence would narrow, and the one file and
/// destination it names.
struct RefinedSandboxCheck<'a>
{
    refined: &'a [usize],
    source: &'a str,
    target_root: &'a Path,
}

/// Whether a sentence naming one file inside coarse `ModLoader` roots restates
/// where those roots already load it ("copy handling.cfg to your data
/// folder"): the loader reads that file by name anywhere in the mod folder,
/// and the sentence's destination is inside the same folder. Narrowing the
/// install to the named file would drop the folder's other files.
fn is_loaded_by_name_where_it_lies(
    context: &PlanReadmeContext<'_>,
    operations: &[InstallOperation],
    check: &RefinedSandboxCheck<'_>,
) -> bool
{
    let adapter = plan_adapter(&context.options.game_root);
    if !is_source_file(check.source, &context.report.entries) || !adapter.is_loose_loader_data_file(check.source)
    {
        return false;
    }
    return check.refined.iter().all(|index| {
        return operations.get(*index).is_some_and(|coarse| {
            return coarse.target_kind == TargetKind::ModLoader && check.target_root.starts_with(&coarse.target_root);
        });
    });
}

fn is_optional_source(source: &str, option_groups: &[String]) -> bool
{
    let source_lower = source.to_ascii_lowercase();
    if option_groups.iter().any(|option| {
        let option = normalize_path(option).to_ascii_lowercase();
        source_lower == option
            || source_lower.starts_with(&(option.clone() + "/"))
            || option.starts_with(&(source_lower.clone() + "/"))
    })
    {
        return true;
    }
    // Fall back to path *segments*, never arbitrary substrings: a file named
    // `ExtendedCameraSettings.asi` is payload, not an option folder.
    return source_lower.split('/').any(|segment| {
        matches!(
            segment,
            "optional" | "optionals" | "optional files" | "bonus" | "recommended" | "settings"
        )
    });
}

fn target_kind(candidate: &InstallCandidate) -> TargetKind
{
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    return if candidate.component_paths.contains(&Component::ModLoader)
        || candidate.target_strategy == "game root"
        || is_bootstrap_payload_candidate(candidate)
    {
        TargetKind::Bootstrap
    }
    else if candidate.component_paths.contains(&Component::CleoPlugin)
    {
        TargetKind::CleoPlugin
    }
    else if candidate.component_paths.contains(&Component::CleoModules)
    {
        TargetKind::CleoModules
    }
    else if candidate.component_paths.contains(&Component::CleoSaves)
    {
        TargetKind::CleoSaves
    }
    else if candidate.component_paths.contains(&Component::CleoText)
    {
        TargetKind::CleoText
    }
    else if candidate.component_paths.contains(&Component::Cleo)
    {
        TargetKind::Cleo
    }
    else if candidate.component_paths.contains(&Component::Scripts)
    {
        TargetKind::Scripts
    }
    else if candidate.component_paths.contains(&Component::Asi)
    {
        TargetKind::Asi
    } else if candidate.component_paths.contains(&Component::ModLoaderContent)
        || candidate.target_strategy.contains("modloader")
    {
        TargetKind::ModLoader
    }
    else
    {
        TargetKind::DirectManaged
    };
}
