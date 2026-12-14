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
