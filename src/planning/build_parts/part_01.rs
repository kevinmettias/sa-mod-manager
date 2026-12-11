use crate::prelude::*;

/// A content root needs at least two indexed files to be a directory candidate.
const MIN_INDEXED_FILES: usize = 2;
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
    return make_install_plan(report, options, parts);
}

struct PlanReadmeContext<'a>
{
    report: &'a PackageReport,
    index: &'a SourceStatsIndex,
    options: &'a CommandOptions,
    package_id: &'a str,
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
    if root.optional && !option_selected(&options.includes, &source, &[])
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
    /// The install the root is for: placement is the game's own strategy.
    pub(crate) game_root: &'a Path,
}

fn add_readme_operations(
    context: PlanReadmeContext<'_>,
    collections: &mut PlanBuildCollections,
) -> usize
{
    let folder_roots = readme_folder_roots(&context);
    let mut count = 0;
    for instruction in &context.report.readme_instructions
    {
        if should_push_readme_operation(instruction, &context, &folder_roots, collections)
        {
            count += 1;
        }
    }
    return count;
}

/// A folder the author names as one install root, with the destination kind the
/// sentence gives it. Per-file sentences inside such a folder are notes about
/// one file, not a competing placement: without this the note dismantles the
/// author's folder into one operation per file.
struct ReadmeFolderRoot
{
    source: String,
    kind: TargetKind,
}

fn readme_folder_roots(context: &PlanReadmeContext<'_>) -> Vec<ReadmeFolderRoot>
{
    let mut roots = Vec::new();
    for instruction in &context.report.readme_instructions
    {
        if !matches!(instruction.action, ReadmeAction::Copy)
            || instruction.confidence < context.auto_confidence
        {
            continue;
        }
        let (Some(source), Some(target)) = (instruction.source.as_deref(), instruction.target.as_deref())
        else
        {
            continue;
        };
        let source = normalize_path(source);
        // A whole-package sentence ("extract everything") is generic guidance,
        // and one file is not a folder.
        if source == "." || source_is_a_file(&source, &context.report.entries)
        {
            continue;
        }
        if context.index.stats(&source).file_count < MIN_INDEXED_FILES
        {
            continue;
        }
        roots.push(ReadmeFolderRoot {
            source,
            kind: readme_target_kind(target),
        });
    }
    return roots;
}

fn should_push_readme_operation(
    instruction: &ReadmeInstruction,
    context: &PlanReadmeContext<'_>,
    folder_roots: &[ReadmeFolderRoot],
    collections: &mut PlanBuildCollections,
) -> bool
{
    let conditional = instruction.action == ReadmeAction::ConditionalCopy;
    if !matches!(
        instruction.action,
        ReadmeAction::Copy | ReadmeAction::ConditionalCopy
    )
    {
        return false;
    }
    if !conditional && instruction.confidence < context.auto_confidence
    {
        return false;
    }
    let source = match &instruction.source {
        Some(value) => normalize_path(value),
        None => return false,
    };
    let source = collapse_modloader_source(context.report, &context.options.game_root, &source);
    if conditional && !include_names_source(&context.options.includes, &source)
    {
        collections.warnings.push(format!(
            "conditional source offered, not applied: {source} (include it explicitly): {}",
            instruction.text
        ));
        return false;
    }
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
        && !option_selected(&context.options.includes, &source, &context.report.option_groups)
    {
        collections.warnings.push(format!(
            "readme instruction skipped: {source} is an unselected variant/option: {}",
            instruction.text
        ));
        return false;
    }
    let target_kind = readme_target_kind(&target);
    // An author-named folder root outranks a note about one file inside it when
    // the note moves that file to a different kind of destination (usually the
    // game root); otherwise the note adds a side copy and stands.
    if let Some(folder) = folder_roots
        .iter()
        .find(|folder| source_strictly_contains(&folder.source, &source))
    {
        if folder.kind != target_kind
        {
            collections.warnings.push(format!(
                "readme instruction skipped: the readme names {} as one install root, and this sentence moves one file inside it to a different target: {}",
                folder.source, instruction.text
            ));
            return false;
        }
    }
    let readme_target = match resolve_readme_target(&context.options.game_root, context.package_id, &target)
    {
        Ok(readme_target) => readme_target,
        Err(err) => {
            collections
                .warnings
                .push(format!("readme target skipped for {source}: {err}"));
            return false;
        }
    };
    let target_kind = readme_target.kind;
    let target_root = readme_target.root;
    // A runtime distribution's tree lives at the loader's own root; the
    // author's "into modloader" names that layer, not a package sandbox, so
    // the sentence confirms the bootstrap root instead of re-homing it.
    let (target_kind, target_root) = match collections.operations.iter().find(|operation| {
        operation.target_kind == TargetKind::Bootstrap
            && same_source_root(&operation.source_root, &source)
    }) {
        Some(runtime) => (runtime.target_kind, runtime.target_root.clone()),
        None => (target_kind, target_root),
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
    // A whole-package sentence ("place both DLL files into the game folder")
    // is the least specific placement; it never replaces the roots the package
    // layout already resolved.
    if source == "." && !overlapping.is_empty()
    {
        collections.warnings.push(format!(
            "readme instruction skipped: specific package roots are more precise than the whole package: {}",
            instruction.text
        ));
        return false;
    }
    if !overlapping.is_empty()
    {
        // The readme confirms an existing root: keep one operation and attach
        // the prose as evidence. Naming a source as one destination also
        // resolves that source's other candidate placements — they are
        // alternatives, not additional copies.
        // The destination is what matters: two kinds can name the same root
        // (ASI and direct-managed both install at the game root), and then the
        // sentence confirms the plan rather than competing with it.
        let confirmed = collections.operations.iter().position(|operation| {
            same_source_root(&operation.source_root, &source)
                && same_target_root(&operation.target_root, &target_root)
        });
        if let Some(index) = confirmed
        {
            collections.operations[index].notes.extend(notes);
            // The confirmed operation now covers the whole folder, including
            // parts that were split out as separate candidates.
            collections.operations[index].file_count = stats.file_count;
            collections.operations[index].total_bytes = stats.total_bytes;
            drop_alternative_source_operations(
                collections.operations,
                collections.warnings,
                &source,
                &target_root,
            );
            // The author named the whole folder, so a finer split inside it
            // that sends part of the folder elsewhere is an alternative
            // placement too (a CLEO subfolder beside a ModLoader root).
            if !source_is_a_file(&source, &context.report.entries)
            {
                absorb_refined_operations(
                    collections.operations,
                    collections.warnings,
                    &source,
                    &target_root,
                );
            }
            collections.warnings.push(format!(
                "readme instruction confirms package layout: {}",
                instruction.text
            ));
            return true;
        }
        // Package detection is finer than the sentence ("copy modloader",
        // "extract everything"): the specific roots keep their destinations —
        // unless the sentence names a real folder and every finer root is one of
        // its files. Then the author has stated the folder's destination, and
        // any file candidate that would send part of it elsewhere is an
        // alternative placement, not an additional copy. When every candidate
        // already lands inside the named target (a script going to CLEO/, text to
        // CLEO/cleo_text/), the split is the more precise plan and stands.
        let contained: Vec<usize> = overlapping
            .iter()
            .copied()
            .filter(|index| {
                let operation_source = &collections.operations[*index].source_root;
                // The folder's own operation counts as part of the author's
                // folder root; otherwise an equal-source candidate makes the
                // overlap look mixed and the sentence is skipped as "less
                // specific" even though it names the whole folder.
                return same_source_root(&source, operation_source)
                    || source_strictly_contains(&source, operation_source);
            })
            .collect();
        // A split that routes part of the folder *deeper* than the named
        // target (a script into CLEO/cleo_text) is more precise and stands.
        // Splits that all land at the named target itself flatten the
        // folder's own structure, so the folder copy wins instead.
        let deeper_route = overlapping.iter().any(|index| {
            let operation_target = &collections.operations[*index].target_root;
            return operation_target.starts_with(&target_root)
                && !same_target_root(operation_target, &target_root);
        });
        // A coarse detector root (a language wrapper) may own only files that
        // actually sit inside the author's folder. Then the named folder
        // covers that operation's payload too, and it is not a competing root.
        let payload_covered = overlapping.iter().all(|index| {
            operation_payload_within_folder(
                &collections.operations[*index].source_root,
                &source,
                &context.report.install_candidates,
            )
        });
        let names_one_folder = !overlapping.is_empty()
            && !source_is_a_file(&source, &context.report.entries)
            && !deeper_route
            && (contained.len() == overlapping.len() || payload_covered);
        if names_one_folder
        {
            drop_refined_operations(
                collections.operations,
                collections.warnings,
                &overlapping,
                &format!("the author's folder root {source} -> {target}"),
            );
            collections.operations.push(InstallOperation {
                source_root: source,
                target_kind,
                target_root,
                file_count: stats.file_count,
                total_bytes: stats.total_bytes,
                notes,
                optional: conditional,
            });
            collections.warnings.push(format!(
                "readme instruction applied: {}",
                instruction.text
            ));
            return true;
        }
        if !contained.is_empty()
        {
            // The author's folder root still owns files no specific operation
            // covers (a loose config beside a loader subtree). Install those
            // instead of dropping the sentence and leaving them manual.
            let rescued = residual_readme_operations(
                context,
                collections.operations,
                ResidualReadmeRequest {
                    source: &source,
                    target_kind,
                    target_root: &target_root,
                    notes: &notes,
                    optional: conditional,
                },
            );
            if !rescued.is_empty()
            {
                let count = rescued.len();
                collections.operations.extend(rescued);
                collections.warnings.push(format!(
                    "readme instruction applies to {count} file(s) outside the specific roots: {}",
                    instruction.text
                ));
                return true;
            }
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
            let rescued = runtime_files_left_by_refinement(
                context,
                collections.operations,
                &refined,
                &source,
            );
            let remainders = remainder_game_directory_operations(
                context,
                collections.operations,
                &refined,
                &source,
            );
            drop_refined_operations(
                collections.operations,
                collections.warnings,
                &refined,
                &format!("{source} -> {target}"),
            );
            collections.operations.extend(rescued);
            collections.operations.extend(remainders);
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
        optional: conditional,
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

/// Remove the other candidate placements of a source the readme names as one
/// destination: the same folder cannot be both mirrored to the game root and
/// sandboxed under the loader when the author says where it goes.
fn drop_alternative_source_operations(
    operations: &mut Vec<InstallOperation>,
    warnings: &mut Vec<String>,
    source: &str,
    keep_root: &Path,
)
{
    operations.retain(|operation| {
        if !same_source_root(&operation.source_root, source)
            || same_target_root(&operation.target_root, keep_root)
        {
            return true;
        }
        warnings.push(format!(
            "readme instruction consolidates {source}: dropped an alternative placement to {}",
            operation.target_root.display()
        ));
        return false;
    });
}

/// Remove the coarse operations a more specific readme instruction replaces,
/// reporting each removal so the plan explains why it changed.
/// Whether an operation's payload lies inside the author's named folder: it is
/// the folder, a child of it, or a parent whose candidate files all sit under
/// the folder (a language wrapper around the folder's own files).
fn operation_payload_within_folder(
    operation_source: &str,
    folder: &str,
    candidates: &[InstallCandidate],
) -> bool
{
    if same_source_root(operation_source, folder)
        || source_strictly_contains(folder, operation_source)
    {
        return true;
    }
    if !source_strictly_contains(operation_source, folder)
    {
        return false;
    }
    let Some(candidate) = candidates
        .iter()
        .find(|candidate| same_source_root(&candidate.source_root, operation_source))
    else
    {
        return false;
    };
    return candidate
        .file_paths
        .iter()
        .all(|path| path_is_under_folder(&normalize_path(path), folder));
}

/// A confirmed author folder root absorbs the finer splits inside it whose
/// destination differs; the folder copy already carries those files.
fn absorb_refined_operations(
    operations: &mut Vec<InstallOperation>,
    warnings: &mut Vec<String>,
    source: &str,
    target_root: &Path,
)
{
    let absorbed: Vec<usize> = operations
        .iter()
        .enumerate()
        .filter(|(_, operation)| {
            source_strictly_contains(source, &operation.source_root)
                && !same_target_root(&operation.target_root, target_root)
        })
        .map(|(candidate_index, _)| candidate_index)
        .collect();
    if absorbed.is_empty()
    {
        return;
    }
    drop_refined_operations(
        operations,
        warnings,
        &absorbed,
        &format!("the author's folder root {source}"),
    );
}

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
            if !path_is_under_folder(&path, &dropped_source)
                || path_is_under_folder(&path, kept)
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
        if context.options.excludes.contains(&file)
        {
            continue;
        }
        let optional = is_optional_source(&file, option_groups);
        if optional && !option_selected(&context.options.includes, &file, option_groups)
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

/// The caller's includes that select an option folder inside an optional
/// payload root (the payload is a choice; install only what was chosen).
fn selected_option_sources(source: &str, context: &PlanBuildContext<'_>) -> Vec<String>
{
    return context
        .options
        .includes
        .iter()
        .map(|include| normalize_path(include))
        .filter(|include| path_is_under_folder(include, source))
        .filter(|include| is_optional_source(include, &context.report.option_groups))
        .collect();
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
    let source = normalize_path(source);
    let source_is_file = candidate
        .file_paths
        .iter()
        .any(|path| normalize_path(path).eq_ignore_ascii_case(&source));
    let shape = if source_is_file
    {
        SourceShape::File
    }
    else
    {
        SourceShape::Folder
    };
    return plan_adapter(game_root).unknown_folder_target(game_root, &source, shape);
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
    // Placement is the adapter's strategy: GTA IV/V loader layouts, Saints Row's
    // game-root content, and the SA ModLoader/CLEO layout live in `game.rs`.
    return plan_adapter(game_root).target_root(kind, game_root, package_id);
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

fn adapter_overlay_target(game_root: &Path, source: &str) -> Option<PathBuf>
{
    // Overlay recognition is the adapter's strategy: each game knows which
    // tree prefixes its install already carries.
    return plan_adapter(game_root).overlay_target(game_root, source);
}

/// Whether the user selected an option, or a parent folder of it. Choosing a
/// language or option container selects its subtree; requiring every nested
/// path to be listed separately makes a container include impossible.
fn option_selected(includes: &BTreeSet<String>, source: &str, option_groups: &[String]) -> bool
{
    let source = normalize_path(source);
    let source_key = source.to_ascii_lowercase();
    return includes.iter().any(|include| {
        let include = normalize_path(include);
        let include_key = include.to_ascii_lowercase();
        let selects = source_key == include_key
            || source_key.starts_with(&(include_key.clone() + "/"));
        if !selects
        {
            return false;
        }
        // A nested option group is its own choice: selecting the parent
        // language must not pull in every settings variant under it.
        return !option_groups.iter().any(|option| {
            let option_key = normalize_path(option).to_ascii_lowercase();
            return option_key.starts_with(&(include_key.clone() + "/"))
                && option_key != source_key
                && source_key.starts_with(&(option_key.clone() + "/"));
        });
    });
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
    let reshade_shader_operations_value = crate::planning::graphics_overlay::reshade_shader_operations(
        report,
        &options.game_root,
    );
    operations.extend(reshade_shader_operations_value);
    crate::planning::plan_dedupe::collapse_covered_operations(&mut operations, report);
    dedupe_operations(&mut operations);
    retarget_option_overlays(&mut operations, report);
    warnings.extend(
        crate::planning::plan_dedupe::selected_option_collisions(&operations, report)
            .iter()
            .map(crate::planning::plan_dedupe::option_collision_message),
    );
    order_overlay_operations(&mut operations);
    return InstallPlan {
        package_id: parts.package_id,
        package: report.package.clone(),
        game_root: options.game_root.clone(),
        profile: options.profile.clone(),
        operations,
        skipped_options: skipped_options(report, options),
        included_options: options.includes.iter().cloned().collect(),
        warnings,
    };
}

/// Within one destination, a smaller operation is an overlay (a settings
/// variant beside the full tree) and must copy after the larger one so its
/// files win. Readme operations and candidate operations are mixed here, so
/// this ordering is applied to the finished plan rather than to candidates.
fn order_overlay_operations(operations: &mut [InstallOperation])
{
    let mut overlays: BTreeSet<String> = BTreeSet::new();
    for (index, operation) in operations.iter().enumerate()
    {
        for other in operations.iter().skip(index + 1)
        {
            if !same_target_root(&operation.target_root, &other.target_root)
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
/// The option groups the plan leaves out, judged by the same rule that
/// decides whether it installs them: an include in any case, or one of a
/// parent folder, selects an option.
fn skipped_options(report: &PackageReport, options: &CommandOptions) -> Vec<String>
{
    return report
        .option_groups
        .iter()
        .filter(|option| !option_selected(&options.includes, option, &report.option_groups))
        .cloned()
        .collect();
}

/// The install root an accepted readme proposal adds: resolved exactly as the
/// automatic import resolves the same instruction, so the two cannot differ.
pub(crate) fn readme_copy_install_root(request: ReadmeCopyInstallRoot<'_>) -> ModInstallRootJson
{
    let source = normalize_path(request.source);
    let target = normalize_path(request.target);
    let Ok(resolved) = resolve_readme_target(request.game_root, request.package_id, &target) else
    {
        // A target that leaves the game: kept as written, so the install-root
        // validation the caller runs refuses it.
        return ModInstallRootJson {
            source,
            kind: readme_target_kind(&target).to_string(),
            target,
            enabled: true,
            optional: false,
        };
    };
    let target = match resolved.root.strip_prefix(request.game_root)
    {
        Ok(relative) if relative.as_os_str().is_empty() => ".".to_string(),
        Ok(relative) => normalize_path(&relative.display().to_string()),
        Err(_) => target_template(&resolved.kind, request.package_id),
    };
    return ModInstallRootJson {
        source,
        target,
        kind: resolved.kind.to_string(),
        enabled: true,
        optional: false,
    };
}

/// Where a readme copy to `target` lands. A canonical loader word resolves
/// through the game's placement strategy, so a bare "modloader" is the
/// manager's own package folder, the same target the detector candidates use;
/// a literal path stays under the game root; and on a ModLoader game a game
/// asset folder goes into the package's own ModLoader folder.
fn resolve_readme_target(game_root: &Path, package_id: &str, target: &str) -> Result<ReadmeTarget, AppError>
{
    let target_kind = readme_target_kind(target);
    let path = path_from_package_root(target)?;
    let target_root = if is_canonical_readme_target(target)
    {
        let root = target_root_for(&target_kind, game_root, package_id);
        if is_package_gta3_img_target(target)
        {
            root.join("gta3.img")
        }
        else
        {
            root
        }
    }
    else
    {
        game_root.join(path)
    };
    return Ok(overlay_readme_target(OverlayReadmeTarget {
        game_root,
        package_id,
        target,
        target_kind,
        target_root,
    }));
}
/// Order a plan for apply: required operations before optional ones, then by
/// target kind. The sort is stable and has no further key, so operations that
/// tie keep the planner's order; that order puts an overlay after the tree it
/// overlays, and re-sorting by source name would let the tree win again.
 // literal: allow UI tuning threshold is local to this control
pub(crate) fn sort_operations_for_apply(plan: &mut InstallPlan)
{
    plan.operations.sort_by(|left, right| {
        left.optional
            .cmp(&right.optional)
            .then_with(|| target_order(&left.target_kind).cmp(&target_order(&right.target_kind)))
    });
}

struct ReadmeTarget
{
    kind: TargetKind,
    root: PathBuf,
}

/// A ModLoader game keeps a readme's copy of a game asset folder in its
/// virtual tree: `models/` becomes `modloader/<package>/models/`, never a copy
/// over the vanilla game files.
/// A readme-declared target to resolve against the adapter's overlay rules.
struct OverlayReadmeTarget<'a>
{
    game_root: &'a Path,
    package_id: &'a str,
    target: &'a str,
    target_kind: TargetKind,
    target_root: PathBuf,
}

fn overlay_readme_target(
    request: OverlayReadmeTarget<'_>,
) -> ReadmeTarget
{
    let OverlayReadmeTarget {
        game_root,
        package_id,
        target,
        target_kind,
        target_root,
    } = request;
    let adapter = plan_adapter(game_root);
    if target_kind != TargetKind::DirectManaged || !adapter.modloader_overlay_target(target)
    {
        return ReadmeTarget { kind: target_kind, root: target_root };
    }
    let Ok(relative) = path_from_package_root(target) else
    {
        return ReadmeTarget { kind: target_kind, root: target_root };
    };
    let loader = target_root_for(&TargetKind::ModLoader, game_root, package_id);
    return ReadmeTarget { kind: TargetKind::ModLoader, root: loader.join(relative) };
}

/// Whether a caller's include selection names this source (an exact path or a
/// folder containing it).
fn include_names_source(includes: &BTreeSet<String>, source: &str) -> bool
{
    let source = normalize_path(source).to_ascii_lowercase();
    return includes.iter().any(|include| {
        let include = normalize_path(include).to_ascii_lowercase();
        return source == include || source.starts_with(&format!("{include}/"));
    });
}

/// A readme target meaning "the gta3.img folder inside this mod's own
/// ModLoader folder". Analysis cannot name that folder (it may be reading a
/// library copy, and the mod's id is decided at plan time), so the plan
/// resolves the token like the other canonical target words.
pub(crate) const PACKAGE_GTA3_IMG_TARGET: &str = "modloader/gta3.img";

fn is_package_gta3_img_target(target: &str) -> bool
{
    return normalize_path(target).eq_ignore_ascii_case(PACKAGE_GTA3_IMG_TARGET);
}

fn readme_target_kind(target: &str) -> TargetKind
{
    if is_package_gta3_img_target(target)
    {
        return TargetKind::ModLoader;
    }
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

/// Target words that name a destination kind rather than a literal path, so
/// they resolve through the adapter's placement strategy.
fn is_canonical_readme_target(target: &str) -> bool
{
    if is_package_gta3_img_target(target)
    {
        return true;
    }
    return matches!(
        normalize_path(target).to_ascii_lowercase().as_str(),
        "cleo"
            | "cleo_text"
            | "cleo_plugins"
            | "cleo_plugin"
            | "cleo_modules"
            | "cleo_module"
            | "cleo_saves"
            | "cleo_save"
            | "cleo/cleo_text"
            | "cleo/cleo_plugins"
            | "cleo/cleo_modules"
            | "cleo/cleo_saves"
            | "scripts"
            | "script"
            | "modloader"
            | "."
    );
}

fn source_is_a_file(source: &str, entries: &[PackageEntry]) -> bool
{
    let source = normalize_path(source);
    return entries
        .iter()
        .any(|entry| !entry.is_dir && normalize_path(&entry.path) == source);
}

