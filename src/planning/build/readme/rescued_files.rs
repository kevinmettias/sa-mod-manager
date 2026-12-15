//! Files a readme refinement would leave uninstalled, kept as operations of their own: runtime files, plugin configs, residual files and game directories.

use super::{TargetKind, Path, PlanReadmeContext, InstallOperation, is_source_file, normalize_path, is_path_under_folder, is_runtime_layer_file, is_documentation_file_name, file_name, BTreeSet};

/// Where a refined plugin file goes, which its own configs follow.
pub(in crate::planning::build) struct PlannedTarget<'a>
{
    pub(in crate::planning::build) kind: TargetKind,
    pub(in crate::planning::build) root: &'a Path,
}

/// The plugin's own configs a readme refinement to that one plugin file
/// leaves behind. "Copy X.asi to your game directory" narrowed the planned
/// root to the .asi, and `X.ini` beside it (its settings, which the analyzer
/// otherwise keeps with the plugin) was never installed. Each config in the
/// plugin's folder sharing its file stem follows it.
pub(in crate::planning::build) fn plugin_configs_left_by_refinement(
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
    let Some(stem) = super::super::super::analysis::plugin_stem(name) else {
        return Vec::new();
    };
    let mut configs = Vec::new();
    for entry in context.report.entries.iter().filter(|entry| !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        let lower = path.to_ascii_lowercase();
        let (entry_folder, entry_name) = lower.rsplit_once('/').unwrap_or(("", lower.as_str()));
        let is_own_config = entry_folder == folder
            && super::super::super::analysis::plugin_config_stem(entry_name).is_some_and(|config| config == stem);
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

/// Runtime-layer files under a coarse root a readme refines away are never
/// copied by a run, but they must stay visible so `bootstrap-plan` can offer
/// them. Keep each as a bootstrap root at the game root.
pub(in crate::planning::build) fn runtime_files_left_by_refinement(
    context: &PlanReadmeContext<'_>,
    operations: &[InstallOperation],
    dropped: &[usize],
    kept: &str,
) -> Vec<InstallOperation>
{
    let mut rescued = Vec::new();
    for dropped_operation in dropped.iter().filter_map(|index| operations.get(*index))
    {
        let dropped_source = normalize_path(&dropped_operation.source_root);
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

/// Files under the author's folder that no operation installs: the sentence
/// still places them, while the specific roots keep their own destinations.
pub(in crate::planning::build) struct ResidualReadmeRequest<'a>
{
    pub(in crate::planning::build) source: &'a str,
    pub(in crate::planning::build) target_kind: TargetKind,
    pub(in crate::planning::build) target_root: &'a Path,
    pub(in crate::planning::build) notes: &'a [String],
    pub(in crate::planning::build) optional: bool,
}

pub(in crate::planning::build) fn residual_readme_operations(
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
pub(in crate::planning::build) fn remainder_game_directory_operations(
    context: &PlanReadmeContext<'_>,
    operations: &[InstallOperation],
    dropped: &[usize],
    readme_source: &str,
) -> Vec<InstallOperation>
{
    let mut created = Vec::new();
    for coarse in dropped.iter().filter_map(|index| operations.get(*index))
    {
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

pub(in crate::planning::build) const GAME_DIRECTORIES: [&str; 8] =
    ["data", "models", "text", "anim", "audio", "movies", "scripts", "txd"];

pub(in crate::planning::build) fn is_game_directory_name(name: &str) -> bool
{
    return GAME_DIRECTORIES
        .iter()
        .any(|directory| directory.eq_ignore_ascii_case(name));
}
