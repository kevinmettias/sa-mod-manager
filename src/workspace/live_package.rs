// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::{
    AppError, BTreeMap, BTreeSet, InstallPlan, ModConfigJson, Path, fs, normalize_path,
    read_mod_config_json, state_directory,
};

/// Whether the previewed roots match the mod's stored config, and exactly how
/// they differ. An import with `--refresh-roots` is only meaningful when the
/// preview says something changed.
pub(crate) fn print_root_drift(plan: &InstallPlan, option_groups: &[String], game_root: &Path)
{
    if is_package_live_inside_game(game_root, &plan.package)
    {
        print_live_package_roots(plan, game_root);
        return;
    }
    let config_path = state_directory(game_root)
        .join("mods")
        .join(&plan.package_id)
        .join("mod.json");
    if !config_path.exists()
    {
        println!("roots: new package (no stored mod.json)");
        return;
    }
    let Ok(config) = read_mod_config_json(&config_path) else {
        println!("roots: stored mod.json could not be read; not compared");
        return;
    };
    let planned_root_pairs_value = planned_root_pairs(plan, game_root);
    let drift = root_drift(&stored_root_pairs(&config), &planned_root_pairs_value);
    if drift.is_empty()
    {
        println!("roots: match the stored config");
        return;
    }
    println!("roots: differ from the stored config");
    for (source, target) in &drift.added
    {
        println!("  added: {source} -> {target}");
    }
    for (source, target) in &drift.removed
    {
        println!("  removed: {source} -> {target}");
    }
    for (source, old, new) in &drift.changed
    {
        println!("  changed: {source}: {old} => {new}");
    }
    if drift.removed.is_empty()
    {
        return;
    }
    let includes = suggested_includes(option_groups, &drift.removed);
    if includes.is_empty()
    {
        println!(
            "roots: the removals are a plan change, not a missing option; review them before refreshing"
        );
        return;
    }
    println!("roots: a refresh without the right selection would remove the roots above");
    for include in includes
    {
        println!("  keep it with: --include \"{include}\"");
    }
}

/// A live package's stored roots describe a deployment over the folder itself;
/// the fresh analysis is a different proposal, not a correction. Report the
/// stored roots and whether their sources still exist instead of inviting a
/// refresh that would copy or relocate the folder.
fn print_live_package_roots(plan: &InstallPlan, game_root: &Path)
{
    println!(
        "roots: the package is a live folder inside the game; its stored roots deploy it in place (import never copies it)"
    );
    let matches = stored_mods_for_package(game_root, &plan.package);
    if matches.is_empty()
    {
        println!(
            "roots: no stored mod config names this folder; use `adopt` to register it in place"
        );
        return;
    }
    if matches.len() > 1
    {
        println!(
            "roots: {} stored mod configs name this folder; resolve the duplicate first",
            matches.len()
        );
        return;
    }
    let [config] = matches.as_slice() else {
        return;
    };
    println!("roots: mod `{}`", config.id);
    let mut enabled = 0usize;
    let mut missing = 0usize;
    for root in config.install_roots.iter().filter(|root| root.enabled)
    {
        enabled = enabled.saturating_add(1);
        if !plan.package.join(&root.source).exists()
        {
            missing = missing.saturating_add(1);
            println!("  missing source: {} -> {}", root.source, root.target);
        }
    }
    if missing == 0
    {
        println!("  stored roots: {enabled} enabled; sources present in the live folder");
    }
}

pub(crate) struct RootDrift
{
    pub(crate) added: Vec<(String, String)>,
    pub(crate) removed: Vec<(String, String)>,
    pub(crate) changed: Vec<(String, String, String)>,
}

impl RootDrift
{
    pub(crate) fn is_empty(&self) -> bool
    {
        return self.added.is_empty() && self.removed.is_empty() && self.changed.is_empty();
    }
}

fn planned_root_pairs(plan: &InstallPlan, game_root: &Path) -> Vec<(String, String)>
{
    return plan
        .operations
        .iter()
        .map(|operation| {
            let target = operation
                .target_root
                .strip_prefix(game_root)
                .map(|relative| relative.display().to_string())
                .unwrap_or_else(|_| operation.target_root.display().to_string());
            return (root_key(&operation.source_root), root_key(&target));
        })
        .collect();
}

fn stored_root_pairs(config: &ModConfigJson) -> Vec<(String, String)>
{
    return config
        .install_roots
        .iter()
        .filter(|root| root.enabled)
        .map(|root| (root_key(&root.source), root_key(&root.target)))
        .collect();
}

/// The option paths that would re-select the stored roots the preview skipped.
/// A stored root under an option needs that option included; the deepest
/// matching option is the smallest selection that keeps it.
pub(crate) fn suggested_includes(
    option_groups: &[String],
    removed: &[(String, String)],
) -> BTreeSet<String>
{
    let mut includes = BTreeSet::new();
    for (source, _) in removed
    {
        let source = source.to_ascii_lowercase();
        let mut best: Option<&String> = None;
        for option in option_groups
        {
            let option_lower = option.to_ascii_lowercase();
            let selects = source == option_lower
                || source.starts_with(&(option_lower.clone() + "/"));
            if !selects
            {
                continue;
            }
            let deeper = best
                .map(|current| option.matches('/').count() > current.matches('/').count())
                .unwrap_or(true);
            if deeper
            {
                best = Some(option);
            }
        }
        if let Some(option) = best
        {
            includes.insert(option.clone());
        }
    }
    return includes;
}

/// Whether the package being previewed is a live folder inside the game (an
/// adopted mod) rather than an archive or library source.
pub(crate) fn is_package_live_inside_game(game_root: &Path, package: &Path) -> bool
{
    let root = path_key(game_root);
    let package = path_key(package);
    return package == root || package.starts_with(&(root + "/"));
}

pub(crate) fn root_key(path: &str) -> String
{
    let normalized = normalize_path(path).replace('\\', "/");
    let trimmed = normalized.trim_end_matches('/');
    if trimmed.is_empty()
    {
        return ".".to_string();
    }
    return trimmed.to_ascii_lowercase();
}

/// Pairwise drift by source: a source only on one side is added/removed; a
/// source on both sides with different targets is changed.
pub(crate) fn root_drift(stored: &[(String, String)], planned: &[(String, String)]) -> RootDrift
{
    let mut stored_by_source: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (source, target) in stored
    {
        stored_by_source
            .entry(source.as_str())
            .or_default()
            .insert(target.as_str());
    }
    let mut planned_by_source: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (source, target) in planned
    {
        planned_by_source
            .entry(source.as_str())
            .or_default()
            .insert(target.as_str());
    }
    let mut sources: BTreeSet<&str> = BTreeSet::new();
    sources.extend(stored_by_source.keys());
    sources.extend(planned_by_source.keys());
    let mut drift = RootDrift {
        added: Vec::new(),
        removed: Vec::new(),
        changed: Vec::new(),
    };
    for source in sources
    {
        let stored_targets: BTreeSet<&str> = stored_by_source
            .get(source)
            .cloned()
            .unwrap_or_default();
        let planned_targets: BTreeSet<&str> = planned_by_source
            .get(source)
            .cloned()
            .unwrap_or_default();
        if stored_targets.is_empty()
        {
            for target in planned_targets
            {
                drift.added.push((source.to_string(), target.to_string()));
            }
            continue;
        }
        if planned_targets.is_empty()
        {
            for target in stored_targets
            {
                drift.removed.push((source.to_string(), target.to_string()));
            }
            continue;
        }
        if stored_targets != planned_targets
        {
            drift.changed.push((
                source.to_string(),
                join_targets(&stored_targets),
                join_targets(&planned_targets),
            ));
        }
    }
    return drift;
}

fn join_targets(targets: &BTreeSet<&str>) -> String
{
    return targets.iter().copied().collect::<Vec<_>>().join(", ");
}

/// An import of a live folder that already backs a mod must not copy it into
/// the library: the stored roots deploy the folder in place, and a copy would
/// sit beside it as a second managed revision. A folder with no stored config
/// is a first import and still copies.
pub(crate) fn refuse_live_reimport(
    game_root: &Path,
    package: &Path,
    analyzed_id: &str,
) -> Result<(), AppError>
{
    if !is_package_live_inside_game(game_root, package)
    {
        return Ok(());
    }
    let matches = stored_mods_for_package(game_root, package);
    if matches.is_empty()
    {
        return Ok(());
    }
    let ids: Vec<&str> = matches.iter().map(|config| config.id.as_str()).collect();
    return Err(AppError::Usage(format!(
        "{} is the live folder of the imported mod `{}` (analyzed as `{analyzed_id}`); importing it again would copy the folder into the library and create a second managed revision beside it. This mod deploys in place: edit its folder, or use `adopt`/`dev-link` to manage it; import the original archive for a managed copy",
        package.display(),
        ids.join("`, `")
    )));
}

/// A path compared the way the file system resolves it: made absolute (so a
/// path relative to the current folder, or one through `.` or `..`, names
/// the same folder as its absolute spelling), separators unified, case
/// folded, no trailing separator.
fn path_key(path: &Path) -> String
{
    let resolved = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    return resolved
        .display()
        .to_string()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_lowercase();
}

/// Stored configs whose `package` is this live folder (at most one should).
fn stored_mods_for_package(game_root: &Path, package: &Path) -> Vec<ModConfigJson>
{
    let Ok(entries) = fs::read_dir(state_directory(game_root).join("mods")) else
    {
        return Vec::new();
    };
    let mut matches = Vec::new();
    for entry in entries.flatten()
    {
        let Ok(config) = read_mod_config_json(&entry.path().join("mod.json")) else
        {
            continue;
        };
        if is_same_package_path(&config.package, package)
        {
            matches.push(config);
        }
    }
    return matches;
}

fn is_same_package_path(left: &Path, right: &Path) -> bool
{
    return path_key(left) == path_key(right);
}
