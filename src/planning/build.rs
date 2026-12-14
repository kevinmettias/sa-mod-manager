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

/// Whether `path` is an excluded install root or lies inside one: an excluded
/// folder takes everything under it. Matched as an exact root only, excluding
/// `modloader` left `modloader/CarA` and `modloader/CarB` installing.
pub(crate) fn is_excluded_path(path: &str, excludes: &BTreeSet<String>) -> bool
{
    return excludes.iter().any(|exclude| is_path_within(path, exclude));
}

/// Where a refined plugin file goes, which its own configs follow.
struct PlannedTarget<'a>
{
    kind: TargetKind,
    root: &'a Path,
}

/// The plugin's own configs a readme refinement to that one plugin file
/// leaves behind. "Copy X.asi to your game directory" narrowed the planned
/// root to the .asi, and `X.ini` beside it (its settings, which the analyzer
/// otherwise keeps with the plugin) was never installed. Each config in the
/// plugin's folder sharing its file stem follows it.
fn plugin_configs_left_by_refinement(
    context: &PlanReadmeContext<'_>,
    source: &str,
    target: PlannedTarget<'_>,
) -> Vec<InstallOperation>
{
    if !is_source_file(source, &context.report.entries)
    {
        return Vec::new();
    }
    let source = normalize_path(source).to_ascii_lowercase();
    let (folder, name) = source.rsplit_once('/').unwrap_or(("", source.as_str()));
    let Some(stem) = super::analysis::plugin_stem(name) else {
        return Vec::new();
    };
    let mut configs = Vec::new();
    for entry in context.report.entries.iter().filter(|entry| !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        let lower = path.to_ascii_lowercase();
        let (entry_folder, entry_name) = lower.rsplit_once('/').unwrap_or(("", lower.as_str()));
        let is_own_config = entry_folder == folder
            && super::analysis::plugin_config_stem(entry_name).is_some_and(|config| config == stem);
        if !is_own_config
        {
            continue;
        }
        let stats = context.index.stats(&path);
        configs.push(InstallOperation {
            source_root: path,
            target_kind: target.kind,
            target_root: target.root.to_path_buf(),
            file_count: stats.file_count,
            total_bytes: stats.total_bytes,
            notes: vec!["config file stays beside its plugin".to_string()],
            optional: false,
        });
    }
    return configs;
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
        let manifest = ManifestPlanContext {
            index: &index,
            options,
            package_id: &package_id,
        };
        add_manifest_operations(report, &manifest, &mut collections);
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
    let mut plan = make_install_plan(report, options, parts);
    // After the plan splits whole folders: each plugin file then has its own root.
    let placement = CleoPluginPlacement {
        game_root: &options.game_root,
        entries: &report.entries,
    };
    place_cleo_plugins_for_runtime(&placement, &mut plan.operations, &mut plan.warnings);
    warn_unapplied_excludes(&mut plan, &options.excludes);
    warn_unmatched_includes(&mut plan, report, &options.includes);
    return plan;
}

/// Report each exclude that lies strictly inside a root the plan installs
/// whole (a readme's "copy the modloader folder" merges the folders `plan`
/// lists): the run copies that root entire, so the exclude cannot apply, and
/// it was dropped without a word while the folder installed anyway.
fn warn_unapplied_excludes(plan: &mut InstallPlan, excludes: &BTreeSet<String>)
{
    for exclude in excludes
    {
        let enclosing = plan
            .operations
            .iter()
            .find(|operation| is_path_within(exclude, &operation.source_root));
        if let Some(operation) = enclosing
        {
            plan.selection_warnings.push(format!(
                "--exclude `{exclude}` was not excluded: it lies inside install root `{}`, which installs whole; exclude that root instead",
                operation.source_root
            ));
        }
    }
}

/// Report each include that names no file or folder of the package. Option
/// names keep the package's own folders (`Car Pack v2/Optional/HD`), so a
/// shorter spelling selected nothing, said nothing, and an import stored
/// the choice without the option it meant.
fn warn_unmatched_includes(plan: &mut InstallPlan, report: &PackageReport, includes: &BTreeSet<String>)
{
    for include in includes
    {
        let names_files = report.entries.iter().any(|entry| is_path_within(&entry.path, include));
        if names_files
        {
            continue;
        }
        let options = if report.option_groups.is_empty()
        {
            "this package has no options".to_string()
        }
        else
        {
            format!("its options are: {}", report.option_groups.join(", "))
        };
        plan.selection_warnings.push(format!(
            "--include `{include}` names nothing in this package, so nothing was included; {options}"
        ));
    }
}

/// Whether `path` is `root` or lies under it, by whole path segments and
/// without regard to case or slash direction. `.` and the empty root hold
/// everything.
fn is_path_within(path: &str, root: &str) -> bool
{
    let root = normalize_path(root).to_ascii_lowercase();
    if root.is_empty() || root == "."
    {
        return true;
    }
    let path = normalize_path(path).to_ascii_lowercase();
    return path == root || path.starts_with(&format!("{root}/"));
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

/// What turning a wrap's recorded roots into operations needs: the package's
/// file sizes, the install, and the id the import gives the mod.
struct ManifestPlanContext<'a>
{
    index: &'a SourceStatsIndex,
    options: &'a CommandOptions,
    package_id: &'a str,
}

fn add_manifest_operations(
    report: &PackageReport,
    context: &ManifestPlanContext<'_>,
    collections: &mut PlanBuildCollections,
)
{
    for root in &report.manifest_roots
    {
        push_manifest_operation(root, context, collections);
    }
}
fn push_manifest_operation(
    root: &ManifestInstallRoot,
    context: &ManifestPlanContext<'_>,
    collections: &mut PlanBuildCollections,
)
{
    let options = context.options;
    let source = normalize_path(&root.source);
    if path_from_package_root(&source).is_err()
    {
        collections.warnings.push(format!(
            "manifest source skipped: unsafe or absolute path `{source}`"
        ));
        return;
    }
    if !root.enabled || is_excluded_path(&source, &options.excludes)
    {
        return;
    }
    if root.optional && !is_option_selected(&options.includes, &source, &[])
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
    // A wrap records the mod's ModLoader folder by the exporting game's id;
    // imported, the mod owns the folder its own id names, or two mods of
    // different ids would share one.
    let target_rel = if root.kind == TargetKind::ModLoader
    {
        own_modloader_folder(&target_rel, context.package_id)
    }
    else
    {
        target_rel
    };
    let stats = context.index.stats(&source);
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

/// A target under `modloader/<folder>` with the mod's own folder in place of
/// `<folder>`; any deeper part (`gta3.img`) keeps its place. Other targets
/// are returned as they are.
fn own_modloader_folder(target: &Path, package_id: &str) -> PathBuf
{
    let mut parts = target.components();
    let first = parts.next().map(|part| part.as_os_str().to_string_lossy().to_ascii_lowercase());
    let has_folder = parts.next().is_some();
    if first.as_deref() != Some("modloader") || !has_folder
    {
        return target.to_path_buf();
    }
    let mut own = PathBuf::from("modloader").join(crate::settings::modloader_folder_name(package_id));
    own.extend(parts);
    return own;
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
        if source == "." || is_source_file(&source, &context.report.entries)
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
    // An excluded root is left out whichever operation names it; readme
    // operations never checked, so excluding their root installed it anyway.
    if is_excluded_path(&source, &context.options.excludes)
    {
        return false;
    }
    if conditional && !is_include_naming_source(&context.options.includes, &source)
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
        && !is_option_selected(&context.options.includes, &source, &context.report.option_groups)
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
        .find(|folder| is_strictly_contained_by_source(&folder.source, &source))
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
            && is_same_source_root(&operation.source_root, &source)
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
        .filter(|(_, operation)| has_source_overlap(&operation.source_root, &source))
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
            is_same_source_root(&operation.source_root, &source)
                && is_same_target_root(&operation.target_root, &target_root)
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
            if !is_source_file(&source, &context.report.entries)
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
                return is_same_source_root(&source, operation_source)
                    || is_strictly_contained_by_source(&source, operation_source);
            })
            .collect();
        // A split that routes part of the folder *deeper* than the named
        // target (a script into CLEO/cleo_text) is more precise and stands.
        // Splits that all land at the named target itself flatten the
        // folder's own structure, so the folder copy wins instead.
        let deeper_route = overlapping.iter().any(|index| {
            let operation_target = &collections.operations[*index].target_root;
            return operation_target.starts_with(&target_root)
                && !is_same_target_root(operation_target, &target_root);
        });
        // A coarse detector root (a language wrapper) may own only files that
        // actually sit inside the author's folder. Then the named folder
        // covers that operation's payload too, and it is not a competing root.
        let payload_covered = overlapping.iter().all(|index| {
            is_operation_payload_within_folder(
                &collections.operations[*index].source_root,
                &source,
                &context.report.install_candidates,
            )
        });
        let names_one_folder = !overlapping.is_empty()
            && !is_source_file(&source, &context.report.entries)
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
                is_strictly_contained_by_source(&collections.operations[*index].source_root, &source)
            })
            .collect();
        let restated = RefinedSandboxCheck {
            refined: &refined,
            source: &source,
            target_root: &target_root,
        };
        if !refined.is_empty() && is_loaded_by_name_where_it_lies(context, collections.operations, &restated)
        {
            let confirmed = collections
                .operations
                .iter_mut()
                .enumerate()
                .filter(|(index, _)| refined.contains(index));
            confirmed.for_each(|(_, coarse)| coarse.notes.extend(notes.iter().cloned()));
            collections.warnings.push(format!(
                "readme instruction confirms package layout: {}",
                instruction.text
            ));
            return true;
        }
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
            let configs = plugin_configs_left_by_refinement(
                context,
                &source,
                PlannedTarget {
                    kind: target_kind,
                    root: &target_root,
                },
            );
            collections.operations.extend(rescued);
            collections.operations.extend(remainders);
            collections.operations.extend(configs);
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
fn has_source_overlap(left: &str, right: &str) -> bool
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
        if !is_same_source_root(&operation.source_root, source)
            || is_same_target_root(&operation.target_root, keep_root)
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
            is_strictly_contained_by_source(source, &operation.source_root)
                && !is_same_target_root(&operation.target_root, target_root)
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

/// Remove the coarse operations a more specific readme instruction replaces,
/// reporting each removal so the plan explains why it changed.
/// Whether an operation's payload lies inside the author's named folder: it is
/// the folder, a child of it, or a parent whose candidate files all sit under
/// the folder (a language wrapper around the folder's own files).
fn is_operation_payload_within_folder(
    operation_source: &str,
    folder: &str,
    candidates: &[InstallCandidate],
) -> bool
{
    if is_same_source_root(operation_source, folder)
        || is_strictly_contained_by_source(folder, operation_source)
    {
        return true;
    }
    if !is_strictly_contained_by_source(operation_source, folder)
    {
        return false;
    }
    let Some(candidate) = candidates
        .iter()
        .find(|candidate| is_same_source_root(&candidate.source_root, operation_source))
    else
    {
        return false;
    };
    return candidate
        .file_paths
        .iter()
        .all(|path| is_path_under_folder(&normalize_path(path), folder));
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
fn is_bootstrap_payload_candidate(candidate: &InstallCandidate) -> bool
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

fn adapter_overlay_target(game_root: &Path, source: &str) -> Option<PathBuf>
{
    // Overlay recognition is the adapter's strategy: each game knows which
    // tree prefixes its install already carries.
    return plan_adapter(game_root).overlay_target(game_root, source);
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
    crate::planning::plan_dedupe::split_enclosing_operations(&mut operations, report);
    dedupe_operations(&mut operations);
    retarget_option_overlays(&mut operations, report);
    warnings.extend(
        crate::planning::plan_dedupe::selected_option_collisions(&operations, report)
            .iter()
            .map(crate::planning::plan_dedupe::option_collision_message),
    );
    order_overlay_operations(&mut operations);
    let includes = includes_with_recorded_choices(report, &operations, &options.includes);
    return InstallPlan {
        package_id: parts.package_id,
        package: report.package.clone(),
        game_root: options.game_root.clone(),
        profile: options.profile.clone(),
        operations,
        skipped_options: skipped_options(report, &includes),
        included_options: includes.into_iter().collect(),
        warnings,
        selection_warnings: Vec::new(),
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

/// Within one destination, a smaller operation is an overlay (a settings
/// variant beside the full tree) and must copy after the larger one so its
/// files win. Readme operations and candidate operations are mixed here, so
/// this ordering is applied to the finished plan rather than to candidates.
fn order_overlay_operations(operations: &mut [InstallOperation])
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
        for other in operations.iter().skip(index + 1)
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

/// The option groups the plan leaves out, judged by the same rule that
/// decides whether it installs them: an include in any case, or one of a
/// parent folder, selects an option.
/// The caller's includes, and for a wrap the options its recorded roots
/// install: the wrap carries the choice the exporting game made as roots,
/// not as includes, and an imported mod must still list it as chosen.
fn includes_with_recorded_choices(
    report: &PackageReport,
    operations: &[InstallOperation],
    includes: &BTreeSet<String>,
) -> BTreeSet<String>
{
    let mut chosen = includes.clone();
    if report.manifest_roots.is_empty()
    {
        return chosen;
    }
    for option in &report.option_groups
    {
        let option_key = normalize_path(option).to_ascii_lowercase();
        let installed = operations.iter().any(|operation| {
            let source = normalize_path(&operation.source_root).to_ascii_lowercase();
            return source == option_key || source.starts_with(&format!("{option_key}/"));
        });
        if installed
        {
            chosen.insert(option.clone());
        }
    }
    return chosen;
}

fn skipped_options(report: &PackageReport, includes: &BTreeSet<String>) -> Vec<String>
{
    return report
        .option_groups
        .iter()
        .filter(|option| !is_option_selected(includes, option, &report.option_groups))
        .cloned()
        .collect();
}

/// Whether the user selected an option, or a parent folder of it. Choosing a
/// language or option container selects its subtree; requiring every nested
/// path to be listed separately makes a container include impossible.
fn is_option_selected(includes: &BTreeSet<String>, source: &str, option_groups: &[String]) -> bool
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
// literal: allow UI tuning threshold is local to this control
/// Where a readme copy to `target` lands. A canonical loader word resolves
/// through the game's placement strategy, so a bare "modloader" is the
/// manager's own package folder, the same target the detector candidates use;
/// a literal path stays under the game root; and on a ModLoader game a game
/// asset folder goes into the package's own ModLoader folder.
fn resolve_readme_target(game_root: &Path, package_id: &str, target: &str) -> Result<ReadmeTarget, AppError>
{
    let target_kind = readme_target_kind(target);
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
        let path = path_from_package_root(target)?;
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
    if target_kind != TargetKind::DirectManaged || !adapter.is_modloader_overlay_target(target)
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

/// Whether a caller's include selection names this source (an exact path or a
/// folder containing it).
fn is_include_naming_source(includes: &BTreeSet<String>, source: &str) -> bool
{
    let source = normalize_path(source).to_ascii_lowercase();
    return includes.iter().any(|include| {
        let include = normalize_path(include).to_ascii_lowercase();
        return source == include || source.starts_with(&format!("{include}/"));
    });
}

fn is_source_file(source: &str, entries: &[PackageEntry]) -> bool
{
    let source = normalize_path(source);
    return entries
        .iter()
        .any(|entry| !entry.is_dir && normalize_path(&entry.path) == source);
}

/// A readme target meaning "the gta3.img folder inside this mod's own
/// ModLoader folder". Analysis cannot name that folder (it may be reading a
/// library copy, and the mod's id is decided at plan time), so the plan
/// resolves the token like the other canonical target words.
pub(crate) const PACKAGE_GTA3_IMG_TARGET: &str = "modloader/gta3.img";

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
/// Send `.cleo` plugins where the CLEO that will run loads them.
/// `CLEO/cleo_plugins` is CLEO 5's plugin folder; CLEO 4 reads plugins from
/// `CLEO/` only, and CLEO 5 still reads `CLEO/` as its legacy location.
/// A package that ships CLEO itself (`cleo.asi`) replaces the game's CLEO, so
/// its own layout decides: a plugin it keeps directly in its `cleo/` folder,
/// CLEO 4's layout, goes to `CLEO/`; one in `cleo/cleo_plugins` stays there.
/// Any other package follows the game's CLEO: on an older one, a root bound
/// for `cleo_plugins` goes to `CLEO/`. A game with CLEO 5, or with no CLEO
/// yet, keeps CLEO 5's layout.
fn place_cleo_plugins_for_runtime(placement: &CleoPluginPlacement<'_>, operations: &mut [InstallOperation], warnings: &mut Vec<String>)
{
    let cleo = placement.game_root.join("CLEO");
    let plugins = cleo.join("cleo_plugins");
    let ships_cleo = placement.entries.iter().any(|entry| {
        let path = normalize_path(&entry.path).to_ascii_lowercase();
        return !entry.is_dir && path.rsplit('/').next() == Some("cleo.asi");
    });
    let bound_for_plugins = operations
        .iter_mut()
        .filter(|operation| is_same_target_root(&operation.target_root, &plugins));
    if ships_cleo
    {
        for operation in bound_for_plugins.filter(|operation| is_cleo4_layout_plugin(&operation.source_root))
        {
            operation.target_root.clone_from(&cleo);
        }
        return;
    }
    if !crate::workspace::is_legacy_cleo_runtime(placement.game_root)
    {
        return;
    }
    let mut moved = 0usize;
    for operation in bound_for_plugins
    {
        operation.target_root.clone_from(&cleo);
        moved = moved.saturating_add(1);
    }
    if moved > 0
    {
        warnings.push(format!(
            "this game runs CLEO 4, which loads plugins from CLEO/ only: {moved} plugin root(s) install there instead of CLEO/cleo_plugins"
        ));
    }
}

/// The game a plan installs into and the package's own files, which say
/// whether it ships CLEO itself.
struct CleoPluginPlacement<'a>
{
    game_root: &'a Path,
    entries: &'a [PackageEntry],
}

/// Whether a root bound for the plugin folder holds plugins kept directly in
/// a `cleo/` folder, the CLEO 4 layout: one such plugin, or the `cleo/`
/// folder itself when every file in it is a plugin.
fn is_cleo4_layout_plugin(source: &str) -> bool
{
    let source = normalize_path(source).to_ascii_lowercase();
    let mut parts = source.rsplit('/');
    let name = parts.next().unwrap_or_default();
    let parent = parts.next().unwrap_or_default();
    let is_plugin = Path::new(name).extension().is_some_and(|extension| extension.eq_ignore_ascii_case("cleo"));
    return name == "cleo" || (is_plugin && parent == "cleo");
}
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
    else if candidate.target_strategy == crate::planning::graphics_overlay::ENGINE_FOLDER_STRATEGY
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

    /// CLEO components and the folder under `/game` each one routes to.
    const SAMPLE_CLEO_TARGETS: [(Component, &str); 5] = [
        (Component::Cleo, "CLEO"),
        (Component::CleoText, "CLEO/cleo_text"),
        (Component::CleoPlugin, "CLEO/cleo_plugins"),
        (Component::CleoModules, "CLEO/cleo_modules"),
        (Component::CleoSaves, "CLEO/cleo_saves"),
    ];

    #[test] // literal: allow test fixture value is the specimen under judgment
    fn cleo_components_route_to_their_own_folders()
    {
        // literal: allow test fixture value is the specimen under judgment
        let game = Path::new("/game"); // literal: allow test fixture value is the specimen under judgment
        for (component, relative) in SAMPLE_CLEO_TARGETS
        {
            let kind = target_kind(&candidate_with(component));
            assert_eq!(target_root_for(&kind, game, "pkg"), game.join(relative));
        }
    }

    #[test]
    fn an_option_variant_is_retargeted_onto_the_modloader_tree_it_variants()
    {
        let small: BTreeSet<String> = ["MixSets.ini".to_string()].into();
        let large: BTreeSet<String> =
            ["MixSets.asi".to_string(), "MixSets.ini".to_string()].into();
        let tree = operation_error(TargetKind::ModLoader, "/game/modloader/100_pkg", SAMPLE_COUNT);
        assert!(
            is_option_overlay(&small, &tree, &large),
            "a one-file settings variant overlays the tree that ships the same file name"
        );
        assert!(
            !is_option_overlay(&large, &tree, &large),
            "equal file sets are alternatives, not an overlay of one another"
        );
        let direct = operation_error(TargetKind::DirectManaged, "/game", SAMPLE_COUNT);
        assert!(
            !is_option_overlay(&small, &direct, &large),
            "only a ModLoader tree owns the overlay destination"
        );
    }

    fn operation_error(kind: TargetKind, target: &str, files: usize) -> InstallOperation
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

    #[test]
    fn source_overlap_is_segment_aware_and_root_covers_everything()
    {
        assert!(has_source_overlap("modloader", "modloader/.data"));
        assert!(has_source_overlap("modloader/.data", "modloader"));
        assert!(has_source_overlap(".", "CLEO"));
        assert!(has_source_overlap("CLEO", "CLEO"));
        assert!(!has_source_overlap("CLEO", "CLEOPlus"));
        assert!(!has_source_overlap("modloader", "modloader2"));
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
        assert!(is_same_target_root(
            &game.join("modloader").join("SomeMod"),
            &game.join("modloader\\someMod")
        ));
        assert!(!is_same_target_root(&game.join("modloader"), &game.join("CLEO")));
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
}
