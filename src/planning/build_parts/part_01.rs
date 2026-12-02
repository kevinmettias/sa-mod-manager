use crate::prelude::*;
const TARGET_ORDER_CLEO: u8 = 2;
const TARGET_ORDER_CLEO_MODULES: u8 = 3;
const TARGET_ORDER_CLEO_PLUGIN: u8 = 4;
const TARGET_ORDER_CLEO_TEXT: u8 = 5;
const TARGET_ORDER_CLEO_SAVES: u8 = 6;
const TARGET_ORDER_SCRIPTS: u8 = 7;
const TARGET_ORDER_ASI: u8 = 8;
const TARGET_ORDER_DIRECT_MANAGED: u8 = 9;

#[cfg(test)]
const TEST_ARCHIVE_BYTES: u64 = 10;
#[cfg(test)]
const TEST_LOOKALIKE_BYTES: u64 = 99;
#[cfg(test)]
const TEST_HANDLING_BYTES: u64 = 20;
#[cfg(test)]
const TEST_ANIM_BYTES: u64 = 5;
#[cfg(test)]
const TEST_MODEL_BYTES: u64 = 7;
#[cfg(test)]
const EXPECTED_ARCHIVE_ENTRY_COUNT: usize = 3;
#[cfg(test)]
const EXPECTED_ARCHIVE_BYTES: u64 = 35;
#[cfg(test)]
const EXPECTED_ROOT_ENTRY_COUNT: usize = 5;
#[cfg(test)]
const EXPECTED_ROOT_BYTES: u64 = 141;
use crate::settings::ReadmeThresholds;

pub(crate) fn build_install_plan(report: &PackageReport, options: &CommandOptions) -> InstallPlan
{
    return build_install_plan_with(report, options, ReadmeThresholds::from_settings());
}

/// Build a plan with explicit readme thresholds instead of the process-global
/// config. Production calls [`build_install_plan`]; tests pass fixed thresholds so
/// their assertions do not depend on the developer's local config file.
pub(crate) fn build_install_plan_with(
    report: &PackageReport,
    options: &CommandOptions,
    thresholds: ReadmeThresholds,
) -> InstallPlan
{
    let package_id = package_id(&report.package);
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
        add_manifest_operations(report, &index, options, &mut collections);
    }
    else
    {
        // The package's own layout is authoritative: its candidates describe
        // where every file actually sits. Readme prose is layered on top only
        // for sources the candidate set does not already place, so generic
        // "how to install a CLEO mod" guidance cannot rewrite the plan for a
        // self-describing package.
        add_candidate_operations(report, options, &package_id, &mut collections);
        add_readme_operations(
            PlanReadmeContext {
                report,
                index: &index,
                options,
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
    return make_install_plan(report, options, parts);
}

struct PlanReadmeContext<'a>
{
    report: &'a PackageReport,
    index: &'a SourceStatsIndex,
    options: &'a CommandOptions,
    auto_confidence: f32,
}
fn build_plan_warnings(report: &PackageReport) -> Vec<String>
{
    let mut warnings = report.risks.iter().cloned().collect::<Vec<_>>();
    let context_hints = report.context_hints.iter().cloned();
    warnings.extend(context_hints);
    return warnings;
}

fn add_manifest_operations(
    report: &PackageReport,
    index: &SourceStatsIndex,
    options: &CommandOptions,
    collections: &mut PlanBuildCollections,
)
{
    for root in &report.manifest_roots
    {
        push_manifest_operation(root, index, options, collections);
    }
}
fn push_manifest_operation(
    root: &ManifestInstallRoot,
    index: &SourceStatsIndex,
    options: &CommandOptions,
    collections: &mut PlanBuildCollections,
)
{
    let source = normalize_path(&root.source);
    if path_from_package_root(&source).is_err()
    {
        collections.warnings.push(format!(
            "manifest source skipped: unsafe or absolute path `{source}`"
        ));
        return;
    }
    if !root.enabled || options.excludes.contains(&source)
    {
        return;
    }
    if root.optional && !options.includes.contains(&source)
    {
        collections
            .warnings
            .push(format!("optional manifest source skipped: {source}"));
        return;
    }

    let target_rel = match path_from_package_root(&root.target) {
        Ok(path) => path,
        Err(err) => {
            collections
                .warnings
                .push(format!("manifest target skipped for {source}: {err}"));
            return;
        }
    };
    let stats = index.stats(&source);
    let target_root = options.game_root.join(target_rel);
    collections.operations.push(InstallOperation {
        source_root: source,
        target_kind: root.kind,
        target_root,
        file_count: stats.file_count,
        total_bytes: stats.total_bytes,
        notes: root.notes.clone(),
        optional: root.optional,
    });
}

/// Build the `mod.json` install root a readme "copy source -> target" instruction
/// implies, using the exact kind/target mapping the automatic import path uses so
/// a hand-accepted proposal is indistinguishable from an auto-detected one.
pub(crate) struct ReadmeCopyInstallRoot<'a>
{
    pub(crate) source: &'a str,
    pub(crate) target: &'a str,
    pub(crate) package_id: &'a str,
}

fn add_readme_operations(
    context: PlanReadmeContext<'_>,
    collections: &mut PlanBuildCollections,
) -> usize
{
    let mut count = 0;
    for instruction in &context.report.readme_instructions
    {
        if should_push_readme_operation(instruction, &context, collections)
        {
            count += 1;
        }
    }
    return count;
}

fn should_push_readme_operation(
    instruction: &ReadmeInstruction,
    context: &PlanReadmeContext<'_>,
    collections: &mut PlanBuildCollections,
) -> bool
{
    if !matches!(instruction.action, ReadmeAction::Copy)
        || instruction.confidence < context.auto_confidence
    {
        return false;
    }
    let source = match &instruction.source {
        Some(value) => normalize_path(value),
        None => return false,
    };
    let target = match &instruction.target {
        Some(value) => normalize_path(value),
        None => return false,
    };
    // Readme prose can name an absolute path or escape the package. Never turn
    // that into an operation: the plan's source is joined under the package.
    if path_from_package_root(&source).is_err()
    {
        collections.warnings.push(format!(
            "readme instruction skipped: unsafe or absolute source `{source}`: {}",
            instruction.text
        ));
        return false;
    }
    // A readme sentence can name one variant ("use the 1080p folder"); that is
    // still a choice, not an instruction to install every alternative.
    if is_optional_source(&source, &context.report.option_groups)
        && !context.options.includes.contains(&source)
    {
        collections.warnings.push(format!(
            "readme instruction skipped: {source} is an unselected variant/option: {}",
            instruction.text
        ));
        return false;
    }
    let target_kind = readme_target_kind(&target);
    let target_root = match path_from_package_root(&target) {
        Ok(path) => context.options.game_root.join(path),
        Err(err) => {
            collections
                .warnings
                .push(format!("readme target skipped for {source}: {err}"));
            return false;
        }
    };
    let stats = context.index.stats(&source);
    if stats.file_count == 0
    {
        // A sentence can name a folder the readme talks about without that
        // folder being part of this package; never plan a copy of nothing.
        collections.warnings.push(format!(
            "readme instruction skipped: no package files under {source}: {}",
            instruction.text
        ));
        return false;
    }
    let mut notes = vec![format!("readme evidence: {}", instruction.text)];
    notes.extend(
        instruction
            .confidence_reasons
            .iter()
            .map(|reason| format!("readme confidence: {reason}")),
    );
    // Reconcile the instruction with the package-derived operations. When the
    // readme confirms the same source/target the package layout already
    // implies, keep one operation and attach the readme as evidence. When it
    // disagrees, the package layout wins and the disagreement is reported:
    // prose like "CLEO mods can also go inside modloader" is generic guidance,
    // not a placement decision for this package.
    let overlapping: Vec<usize> = collections
        .operations
        .iter()
        .enumerate()
        .filter(|(_, operation)| sources_overlap(&operation.source_root, &source))
        .map(|(index, _)| index)
        .collect();
    if !overlapping.is_empty()
    {
        // The readme confirms an existing root: keep one operation and attach
        // the prose as evidence.
        if let Some(existing) = collections.operations.iter_mut().find(|operation| {
            same_source_root(&operation.source_root, &source)
                && operation.target_kind == target_kind
                && same_target_root(&operation.target_root, &target_root)
        })
        {
            existing.notes.extend(notes);
            collections.warnings.push(format!(
                "readme instruction confirms package layout: {}",
                instruction.text
            ));
            return true;
        }
        // Package detection is finer than the sentence ("copy modloader",
        // "extract everything"): the specific roots keep their destinations.
        if overlapping.iter().any(|index| {
            source_strictly_contains(&source, &collections.operations[*index].source_root)
        })
        {
            collections.warnings.push(format!(
                "readme instruction skipped: package layout is more specific than {source}: {}",
                instruction.text
            ));
            return false;
        }
        // The readme is finer than the package's coarse guess ("copy the
        // models folder into gta3.img"): the sentence refines the plan, so the
        // coarse root it replaces is dropped rather than installed twice.
        let refined: Vec<usize> = overlapping
            .iter()
            .copied()
            .filter(|index| {
                source_strictly_contains(&collections.operations[*index].source_root, &source)
            })
            .collect();
        if !refined.is_empty()
        {
            drop_refined_operations(
                collections.operations,
                collections.warnings,
                &refined,
                &format!("{source} -> {target}"),
            );
        }
        else
        {
            // Same source, different destination: trust the package's
            // component routing over prose.
            let placed = collections.operations[overlapping[0]].target_root.clone();
            let placed = placed
                .strip_prefix(&context.options.game_root)
                .map(|relative| relative.display().to_string())
                .unwrap_or_else(|_| placed.display().to_string());
            collections.warnings.push(format!(
                "readme instruction skipped: package layout sends {source} to {placed} instead of {target}: {}",
                instruction.text
            ));
            return false;
        }
    }
    collections.operations.push(InstallOperation {
        source_root: source,
        target_kind,
        target_root,
        file_count: stats.file_count,
        total_bytes: stats.total_bytes,
        notes,
        optional: false,
    });
    collections
        .warnings
        .push(format!("readme instruction applied: {}", instruction.text));
    return true;
}

/// True when two package-relative sources cover any of the same files: equal
/// paths, a parent/child pair, or either source naming the whole package.
fn sources_overlap(left: &str, right: &str) -> bool
{
    let left = normalize_path(left).trim_end_matches('/').to_ascii_lowercase();
    let right = normalize_path(right).trim_end_matches('/').to_ascii_lowercase();
    let root_covers_everything = |source: &str| source.is_empty() || source == ".";
    if root_covers_everything(&left) || root_covers_everything(&right)
    {
        return true;
    }
    return left == right
        || left.starts_with(&format!("{right}/"))
        || right.starts_with(&format!("{left}/"));
}

/// Remove the coarse operations a more specific readme instruction replaces,
/// reporting each removal so the plan explains why it changed.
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

fn same_source_root(left: &str, right: &str) -> bool
{
    let left = normalize_path(left).trim_end_matches('/').to_ascii_lowercase();
    let right = normalize_path(right).trim_end_matches('/').to_ascii_lowercase();
    return left == right;
}

/// True when `parent` names a folder that contains `child` and is not equal to
/// it. The package root (".") contains every other source.
fn source_strictly_contains(parent: &str, child: &str) -> bool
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

fn same_target_root(left: &Path, right: &Path) -> bool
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
            push_split_operations(candidate, &source, &mut context);
        }
        else
        {
            push_plan_operation(candidate, &mut context);
        }
    }
}

fn push_split_operations(
    candidate: &InstallCandidate,
    source: &str,
    context: &mut PlanBuildContext<'_>,
)
{
    let optional = is_optional_source(source, &context.report.option_groups);
    if optional && !context.options.includes.contains(source)
    {
        context
            .warnings
            .push(format!("optional source skipped: {source}"));
        return;
    }
    let target_kind = target_kind(candidate);
    let target_root = adapter_overlay_target(&context.options.game_root, source)
        .unwrap_or_else(|| target_root_for(&target_kind, &context.options.game_root, context.package_id));
    let target_kind = honest_target_kind(target_kind, &target_root, &context.options.game_root);
    let index = SourceStatsIndex::new(context.report);
    for file in &candidate.file_paths
    {
        let file = normalize_path(file);
        if context.options.excludes.contains(&file)
        {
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

fn push_plan_operation(candidate: &InstallCandidate, context: &mut PlanBuildContext)
{
    let source = wrapper_stripped_source(
        normalize_path(&candidate.source_root),
        context.report.shape,
        &context.report.entries,
    );
    if context.options.excludes.contains(&source)
    {
        return;
    }
    let optional = is_optional_source(&source, &context.report.option_groups);
    if optional && !context.options.includes.contains(&source)
    {
        context
            .warnings
            .push(format!("optional source skipped: {source}"));
        return;
    }

    let target_kind = target_kind(candidate);
    let target_root = adapter_overlay_target(&context.options.game_root, &source)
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
        .unwrap_or_else(|| target_root_for(&target_kind, &context.options.game_root, context.package_id));
    let target_kind = honest_target_kind(target_kind, &target_root, &context.options.game_root);
    let stats = if source == normalize_path(&candidate.source_root) {
        SourceStats {
            file_count: candidate.file_count,
            total_bytes: candidate.total_bytes,
        }
    } else {
        // The wrapper prefix changed the source, so recount from the report
        // rather than trusting the candidate's totals for the old root.
        let index = SourceStatsIndex::new(context.report);
        index.stats(&source)
    };
    context.operations.push(InstallOperation {
        source_root: source,
        target_kind,
        target_root,
        file_count: stats.file_count,
        total_bytes: stats.total_bytes,
        notes: candidate.notes.iter().cloned().collect(),
        optional,
    });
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
    return if candidate.component_paths.contains(&Component::ModLoader)
        || candidate.target_strategy == "game root"
        || candidate_is_bootstrap_payload(candidate)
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

/// GTA IV/V have no ModLoader, so an unrecognised top-level payload folder
/// keeps its own name under the game root (`menyooStuff/` for Menyoo). Without
/// this its contents would be flattened into the root.
fn adapter_unknown_folder_target(
    game_root: &Path,
    source: &str,
    candidate: &InstallCandidate,
) -> Option<PathBuf>
{
    if !matches!(plan_adapter(game_root), GameAdapterId::GtaIv | GameAdapterId::GtaV)
    {
        return None;
    }
    let source = normalize_path(source);
    let is_file = candidate
        .file_paths
        .iter()
        .any(|path| normalize_path(path).eq_ignore_ascii_case(&source));
    if is_file || source.is_empty() || source == "."
    {
        return None;
    }
    return Some(game_root.join(&source));
}

/// A payload that contains a runtime loader/proxy DLL or a game executable is
/// a bootstrap action as a whole: copying it as ordinary mod content would
/// replace the runtime layer without approval.
fn candidate_is_bootstrap_payload(candidate: &InstallCandidate) -> bool
{
    let loaders = crate::constants::loader_proxy_file_names();
    let executables = crate::constants::game_executable_names();
    return candidate.file_paths.iter().any(|path| {
        let name = path
            .rsplit('/')
            .next()
            .unwrap_or(path)
            .to_ascii_lowercase();
        loaders.iter().any(|known| *known == name) || executables.iter().any(|known| *known == name)
    });
}

fn target_root_for(kind: &TargetKind, game_root: &Path, package_id: &str) -> PathBuf
{
    match plan_adapter(game_root)
    {
        GameAdapterId::GtaIv => return gta_iv_target_root(kind, game_root),
        GameAdapterId::GtaV => return gta_v_target_root(kind, game_root),
        // Saints Row mods are loose files relative to the game root; there is no
        // ModLoader/CLEO structure to route into.
        GameAdapterId::SaintsRow2
        | GameAdapterId::SaintsRow3
        | GameAdapterId::SaintsRow3Remastered => return game_root.to_path_buf(),
        GameAdapterId::GtaSa => {}
    }
    return match kind
    {
        TargetKind::ModLoader => game_root
            .join("modloader")
            .join(crate::settings::modloader_folder_name(package_id)),
        TargetKind::Cleo => game_root.join("CLEO"),
        TargetKind::CleoText => game_root.join("CLEO").join("cleo_text"),
        TargetKind::CleoPlugin => game_root.join("CLEO").join("cleo_plugins"),
        TargetKind::CleoModules => game_root.join("CLEO").join("cleo_modules"),
        TargetKind::CleoSaves => game_root.join("CLEO").join("cleo_saves"),
        TargetKind::Asi => game_root.to_path_buf(),
        // SA has no script folder; a `.net.dll` script is not an SA artifact, so
        // keep it beside the executable rather than inventing a loader layout.
        TargetKind::Scripts => game_root.to_path_buf(),
        TargetKind::Bootstrap => game_root.to_path_buf(),
        TargetKind::DirectManaged => game_root.to_path_buf(),
    };
}

/// The adapter that owns a plan target. Detection is local and read-only; an
/// undetected root keeps the historical SA placement so existing behaviour is
/// unchanged.
fn plan_adapter(game_root: &Path) -> GameAdapterId
{
    return discover_install_at(game_root)
        .map(|install| install.adapter)
        .unwrap_or(GameAdapterId::GtaSa);
}

/// GTA IV placement: ASI/plug-ins live in `plugins/`, script mods in `scripts/`,
/// and proxy DLLs stay at the game root. There is no Mod Loader equivalent.
fn gta_iv_target_root(kind: &TargetKind, game_root: &Path) -> PathBuf
{
    return match kind
    {
        TargetKind::ModLoader | TargetKind::Asi | TargetKind::CleoPlugin | TargetKind::CleoModules => {
            game_root.join("plugins")
        }
        TargetKind::Cleo | TargetKind::CleoText | TargetKind::CleoSaves => game_root.join("scripts"),
        TargetKind::Scripts => game_root.join("scripts"),
        TargetKind::Bootstrap | TargetKind::DirectManaged => game_root.to_path_buf(),
    };
}

/// GTA V placement: ASI/plugins load from the game root (ScriptHookV), .NET
/// scripts load from `scripts/`, and packages that already carry a game tree
/// keep it.
fn gta_v_target_root(kind: &TargetKind, game_root: &Path) -> PathBuf
{
    return match kind
    {
        TargetKind::Cleo | TargetKind::CleoText | TargetKind::CleoSaves | TargetKind::Scripts => {
            game_root.join("scripts")
        }
        TargetKind::ModLoader
        | TargetKind::CleoPlugin
        | TargetKind::CleoModules
        | TargetKind::Asi
        | TargetKind::Bootstrap
        | TargetKind::DirectManaged => game_root.to_path_buf(),
    };
}

fn adapter_overlay_target(game_root: &Path, source: &str) -> Option<PathBuf>
{
    return match plan_adapter(game_root)
    {
        GameAdapterId::GtaIv => gta_iv_overlay_target(game_root, source),
        GameAdapterId::GtaV => gta_v_overlay_target(game_root, source),
        GameAdapterId::SaintsRow2
        | GameAdapterId::SaintsRow3
        | GameAdapterId::SaintsRow3Remastered => saints_row_overlay_target(game_root, source),
        GameAdapterId::GtaSa => None,
    };
}

/// A Saints Row package that carries a `Mods/`, `packfiles/` or (Remastered)
/// `cache/` tree keeps that tree; `Mods/<mod>` is how SR2's Juiced patch
/// discovers its mods, and Remastered keeps its `.vpp_pc` archives in `cache/`.
fn saints_row_overlay_target(game_root: &Path, source: &str) -> Option<PathBuf>
{
    let normalized = normalize_path(source);
    let first = normalized.split('/').next()?.to_ascii_lowercase();
    if first != "mods" && first != "packfiles" && first != "cache"
    {
        return None;
    }
    return Some(game_root.join(&normalized));
}

/// A package that already carries a GTA V tree (`update/`, `common/`, `mods/`,
/// `lml/`, ...) keeps the whole overlay-relative prefix, whether the tree sits
/// at the archive root or under an author/locale wrapper folder.
fn gta_v_overlay_target(game_root: &Path, source: &str) -> Option<PathBuf>
{
    const OVERLAY_FOLDERS: [&str; 9] = [
        "update", "common", "platform", "mods", "lml", "scripts", "plugins", "x64", "battleye",
    ];
    const ROOT_ALIASES: [&str; 3] = ["gtav", "gta v", "grand theft auto v"];
    return nested_overlay_target(game_root, source, &ROOT_ALIASES, &OVERLAY_FOLDERS);
}

/// A package that already carries a GTA IV game-folder tree (`update/`,
/// `common/`, `plugins/`, ...) keeps that tree: its contents are copied into the
/// matching folder rather than flattened into the game root.
///
/// `GTAIV`, `IV` and `EFLC` are *container* names for the install itself (or an
/// episode set stored at the install root), so they are stripped: `GTAIV/pc`
/// means `pc`, and `EFLC/TBoGT/common` means `TBoGT/common`. Wrapper prefixes
/// before either kind of folder (`Some Mod/Main Files/common`) do not matter;
/// the tree is found at any depth.
fn gta_iv_overlay_target(game_root: &Path, source: &str) -> Option<PathBuf>
{
    const OVERLAY_FOLDERS: [&str; 8] = [
        "update", "common", "pc", "plugins", "scripts", "platform", "TLAD", "TBoGT",
    ];
    const ROOT_ALIASES: [&str; 3] = ["gtaiv", "iv", "eflc"];
    if plan_adapter(game_root) != GameAdapterId::GtaIv
    {
        return None;
    }
    return nested_overlay_target(game_root, source, &ROOT_ALIASES, &OVERLAY_FOLDERS);
}

/// Find the first path segment that names an overlay folder or a root alias.
/// An overlay folder keeps everything from that segment onward; a root alias is
/// dropped, leaving the install-relative suffix. Wrapper segments before the
/// match are ignored, so `Author/Main Files/common` is the `common` tree.
fn nested_overlay_target(
    game_root: &Path,
    source: &str,
    root_aliases: &[&str],
    overlay_folders: &[&str],
) -> Option<PathBuf>
{
    let normalized = normalize_path(source);
    let parts: Vec<&str> = normalized
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    for (index, part) in parts.iter().enumerate()
    {
        let lower = part.to_ascii_lowercase();
        if root_aliases
            .iter()
            .any(|alias| alias.eq_ignore_ascii_case(&lower))
        {
            let suffix = parts[index + 1..].join("/");
            if suffix.is_empty()
            {
                return Some(game_root.to_path_buf());
            }
            return Some(game_root.join(suffix));
        }
        if overlay_folders
            .iter()
            .any(|folder| folder.eq_ignore_ascii_case(&lower))
        {
            return Some(game_root.join(parts[index..].join("/")));
        }
    }
    return None;
}

fn make_install_plan(
    report: &PackageReport,
    options: &CommandOptions,
    parts: CompletedPlanParts,
) -> InstallPlan
{
    let mut operations = parts.operations;
    let mut warnings = parts.warnings;
    drop_user_data_operations(report, options, &mut operations, &mut warnings);
    dedupe_operations(&mut operations);
    return InstallPlan {
        package_id: parts.package_id,
        package: report.package.clone(),
        game_root: options.game_root.clone(),
        profile: options.profile.clone(),
        operations,
        skipped_options: skipped_options(report, options),
        warnings,
    };
}

/// A package of game saves and the user-profile files written beside them has
/// nothing to install into the game; the save folder (and the save commands)
/// own that data. Drop such operations so the plan is empty and the manual
/// payloads explain what to do instead. A stray save in a real mod package is
/// not enough: the source must contain a save *and* no non-document file that
/// is not user data.
fn drop_user_data_operations(
    report: &PackageReport,
    options: &CommandOptions,
    operations: &mut Vec<InstallOperation>,
    warnings: &mut Vec<String>,
)
{
    let Some(adapter) = discover_install_at(&options.game_root).map(|install| install.adapter) else {
        return;
    };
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
        let has_save = names.iter().any(|name| adapter.is_save_file_name(name));
        let user_data_only = has_save
            && names
                .iter()
                .all(|name| adapter.is_user_data_file_name(name));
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

fn is_documentation_file_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    if is_readme_name(&lower)
    {
        return true;
    }
    let Some((_, extension)) = lower.rsplit_once('.') else {
        return false;
    };
    return matches!(
        extension,
        "txt" | "md" | "html" | "htm" | "url" | "lnk" | "jpg" | "jpeg" | "png" | "nfo"
    );
}
// literal: allow UI tuning threshold is local to this control
fn skipped_options(report: &PackageReport, options: &CommandOptions) -> Vec<String>
{
    // literal: allow UI tuning threshold is local to this control
    return report // literal: allow UI tuning threshold is local to this control
        .option_groups // literal: allow UI tuning threshold is local to this control
        .iter() // literal: allow UI tuning threshold is local to this control
        .filter(|option| !options.includes.contains(&normalize_path(option))) // literal: allow UI tuning threshold is local to this control
        .cloned()
        .collect();
}

pub(crate) fn readme_copy_install_root(request: ReadmeCopyInstallRoot<'_>) -> ModInstallRootJson
{
    let source = request.source;
    let target = request.target;
    let package_id = request.package_id;
    let kind = readme_target_kind(target);
    return ModInstallRootJson {
        source: normalize_path(source),
        target: target_template(&kind, package_id),
        kind: kind.to_string(),
        enabled: true,
        optional: false,
    };
}
 // literal: allow UI tuning threshold is local to this control
pub(crate) fn sort_operations_for_apply(plan: &mut InstallPlan)
{
    plan.operations.sort_by(|left, right| {
        left.optional
            .cmp(&right.optional)
            .then_with(|| target_order(&left.target_kind).cmp(&target_order(&right.target_kind)))
            .then_with(|| left.source_root.cmp(&right.source_root))
    });
}

fn readme_target_kind(target: &str) -> TargetKind
{
    return match normalize_path(target).to_ascii_lowercase().as_str()
    {
        "cleo" => TargetKind::Cleo,
        "cleo_text" | "cleo/cleo_text" => TargetKind::CleoText,
        "cleo_plugins" | "cleo_plugin" | "cleo/cleo_plugins" => TargetKind::CleoPlugin,
        "cleo_modules" | "cleo_module" | "cleo/cleo_modules" => TargetKind::CleoModules,
        "cleo_saves" | "cleo_save" | "cleo/cleo_saves" => TargetKind::CleoSaves,
        "scripts" | "script" => TargetKind::Scripts,
        "modloader" => TargetKind::ModLoader,
        "." => TargetKind::DirectManaged,
        _ => TargetKind::DirectManaged,
    };
}
