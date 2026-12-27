//! Places a plugin's config beside its plugin: plugin stems, config siblings and their game-tree mirror.
use crate::prelude::{CandidateRootKey, TargetStrategy};

use super::{BTreeSet, Component, BTreeMap, InstallCandidate, PackageEntry, normalize_path, merge_install_candidate, has_script_extension};

/// The plugin stem a config belongs to. Exact stems win; otherwise a plugin
/// whose stem extends the config stem at a word boundary counts, so
/// `Enhance ParticleTXD.ini` follows
/// `Enhance ParticleTXD (Junior_Djjr).cs`.
pub(in crate::planning::analysis) fn matching_plugin_stem(plugin_stems: &BTreeSet<String>, stem: &str) -> Option<String>
{
    if plugin_stems.contains(stem)
    {
        return Some(stem.to_string());
    }
    for plugin in plugin_stems
    {
        let Some(rest) = plugin.strip_prefix(stem) else {
            continue;
        };
        if rest.starts_with([' ', '(', '-', '_'])
        {
            return Some(plugin.clone());
        }
    }
    return None;
}

/// Config extensions a plugin may ship beside it. What binds a config to its
/// plugin is the shared stem; the container format is incidental (a patch may
/// use `.ini`, `.toml`, `.json`, `.yaml` or `.xml`), so any known config
/// format counts.
// extension-vocabulary: allow: generic configuration file formats recognized beside plugins
pub(in crate::planning::analysis) const PLUGIN_CONFIG_EXTENSIONS: [&str; 7] = ["ini", "cfg", "toml", "json", "yaml", "yml", "xml"];

pub(crate) fn plugin_config_stem(name: &str) -> Option<&str>
{
    let (stem, extension) = name.rsplit_once('.')?;
    if !PLUGIN_CONFIG_EXTENSIONS.contains(&extension)
    {
        return None;
    }
    return Some(stem);
}

pub(crate) fn plugin_stem(name: &str) -> Option<&str>
{
    let (stem, extension) = name.rsplit_once('.')?;
    let lower_name = name.to_ascii_lowercase();
    let is_plugin = extension.eq_ignore_ascii_case("dll")
        || crate::parsing::component_rule_matches_role(&lower_name, "plugin")
        || has_script_extension(&lower_name)
        || crate::declared_names::has_script_plugin_extension(&lower_name);
    return is_plugin.then_some(stem);
}

pub(in crate::planning::analysis) struct GameTreeMirror
{
    pub(in crate::planning::analysis) source: String,
    pub(in crate::planning::analysis) strategy: TargetStrategy,
    pub(in crate::planning::analysis) component: Option<Component>,
}

/// A path below a variant root that mirrors the game tree
/// ("(settings)/2- Medium/CLEO/Urbanize/Urbanize.ini"): the copy source is the
/// tree's own folder so `Urbanize/…` stays under CLEO. A tree folder at the
/// package root is not a mirror (index 0).
pub(in crate::planning::analysis) fn game_tree_mirror(
    path: &str,
    mirror_folders: &[String],
) -> Option<GameTreeMirror>
{
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    for (index, part) in parts.iter().enumerate()
    {
        if index == 0
        {
            continue;
        }
        let lower = part.to_ascii_lowercase();
        let (strategy, component, include_segment) =
            if crate::declared_names::is_script_folder_word(part)
            {
                let Some(strategy) =
                    crate::parsing::component_routing_strategy_for_role("script")
                else
                {
                    continue;
                };
                let Some(component) = crate::parsing::component_for_role("script")
                else
                {
                    continue;
                };
                (strategy, Some(component), true)
            }
            else if crate::declared_names::is_loader_folder_word(part)
            {
                let Some(strategy) =
                    crate::parsing::component_routing_strategy_for_role("loader")
                else
                {
                    continue;
                };
                (strategy, None, true)
            }
            else if mirror_folders
                .iter()
                .any(|folder| folder.eq_ignore_ascii_case(&lower))
            {
                (TargetStrategy::MIRROR_ROOT, None, false)
            }
            else
            {
                continue;
            };
        let end = if include_segment
        {
            index.saturating_add(1)
        }
        else
        {
            index
        };
        let Some(source_parts) = parts.get(..end) else {
            continue;
        };
        return Some(GameTreeMirror {
            source: source_parts.join("/"),
            strategy,
            component,
        });
    }
    return None;
}

/// A plugin's own config shares its file stem (`SkyGfx.asi` beside
/// `skygfx.ini`, `ZolikaPatch.asi` beside `ZolikaPatch.ini`). Such a file must
/// follow the plugin; left uncovered it became a `manual placement` entry even
/// though the plugin already has a placement rule. The stem match is generic
/// and adapter-neutral.
pub(in crate::planning::analysis) fn mark_plugin_config_siblings(
    roots: &mut BTreeMap<CandidateRootKey, InstallCandidate>,
    entries: &[PackageEntry],
    mirror_folders: &[String],
)
{
    let mut plugin_stems: BTreeSet<String> = BTreeSet::new();
    let mut covered: BTreeSet<String> = BTreeSet::new();
    for candidate in roots.values()
    {
        for file in &candidate.file_paths
        {
            let path = normalize_path(file).to_ascii_lowercase();
            covered.insert(path.clone());
            let name = path.rsplit('/').next().unwrap_or(&path);
            if let Some(stem) = plugin_stem(name)
            {
                plugin_stems.insert(stem.to_string());
            }
        }
    }
    for entry in entries.iter().filter(|entry| !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        let lower = path.to_ascii_lowercase();
        let name = lower.rsplit('/').next().unwrap_or(&lower);
        let Some(stem) = plugin_config_stem(name) else {
            continue;
        };
        let has_script_sibling = has_script_beside(entries, &lower, None);
        if covered.contains(&lower)
        {
            // A coarse folder candidate can own a config that belongs beside a
            // CLEO script or its own plugin elsewhere; move it out of the
            // coarse root, which would otherwise install around it.
            let belongs_elsewhere = has_script_sibling || has_plugin_beside(entries, &lower, stem);
            if !belongs_elsewhere || !try_detach_config_from_coarse(roots, &lower, entry.size)
            {
                continue;
            }
        }
        let stem = matching_plugin_stem(&plugin_stems, stem);
        if stem.is_none() && !has_script_sibling
        {
            continue;
        }
        // A stem shared with a CLEO script (not only an ASI/DLL) means the
        // config is that script's: `Enhance ParticleTXD.ini` beside
        // `Enhance ParticleTXD (Junior_Djjr).cs` is read by the script from
        // `CLEO/`, so it follows CLEO rather than the ASI placement rule.
        let script_config = match &stem
        {
            Some(stem) => has_script_beside(entries, &lower, Some(stem)),
            None => has_script_sibling,
        };
        // An option variant often mirrors the game tree
        // ("(settings)/2- Medium/CLEO/Urbanize/Urbanize.ini"). Copying the
        // leaf's parent drops the mirror path, so copy the variant root that
        // contains the tree instead; the game-tree folders keep their names.
        let mirror = game_tree_mirror(&path, mirror_folders);
        let source_root = match &mirror
        {
            Some(mirror) => mirror.source.clone(),
            None if path.contains('/') =>
            {
                path.rsplit_once('/')
                    .map(|(parent, _)| parent)
                    .unwrap_or(&path)
                    .to_string()
            }
            None => path.clone(),
        };
        let mut component_paths = BTreeSet::new();
        match &mirror
        {
            Some(mirror) =>
            {
                component_paths.extend(mirror.component.clone());
            }
            None if !script_config =>
            {
                if let Some(component) = crate::parsing::component_for_role("plugin")
                {
                    component_paths.insert(component);
                }
            }
            None =>
            {
                if let Some(component) = crate::parsing::component_for_role("script")
                {
                    component_paths.insert(component);
                }
            }
        }
        let mut notes = BTreeSet::new();
        if script_config
        {
            notes.insert("script config stays beside its script".to_string());
        }
        else if let Some(stem) = &stem
        {
            notes.insert(format!("Config follows its matching plugin `{stem}`"));
        }
        let target = matching_candidate_strategy(roots, &source_root).unwrap_or_else(|| {
            match &mirror
            {
                Some(mirror) => mirror.strategy.clone(),
                None if script_config =>
                {
                    crate::parsing::component_routing_strategy_for_role("script")
                        .unwrap_or(TargetStrategy::SAME_AS_PLUGIN)
                }
                None =>
                {
                    crate::parsing::component_routing_strategy_for_role("plugin")
                        .unwrap_or(TargetStrategy::SAME_AS_PLUGIN)
                        .with_label("same target as plugin")
                }
            }
        });
        merge_install_candidate(
            roots,
            InstallCandidate {
                target_strategy: target.label().to_string(),
                target,
                package_component: None,
                source_root,
                file_count: 1,
                total_bytes: entry.size,
                component_paths,
                notes,
                file_paths: vec![path.clone()],
            },
        );
    }
}

/// Whether a CLEO script in this config's folder shares the given stem (or
/// any CLEO script when `stem` is None).
pub(in crate::planning::analysis) fn has_script_beside(entries: &[PackageEntry], file_lower: &str, stem: Option<&str>) -> bool
{
    return has_file_beside(entries, file_lower, |name| {
        has_script_extension(name) && stem.is_none_or(|stem| plugin_stem(name) == Some(stem))
    });
}

/// Whether the config's own plugin (an ASI, DLL or CLEO script sharing its
/// file stem) sits in the same folder.
pub(in crate::planning::analysis) fn has_plugin_beside(entries: &[PackageEntry], file_lower: &str, stem: &str) -> bool
{
    return has_file_beside(entries, file_lower, |name| plugin_stem(name) == Some(stem));
}

/// Remove a config file from a coarse folder candidate so it can be placed
/// beside its CLEO script or plugin. Returns false when no coarse root owns
/// it or it already sits under its own parent.
pub(in crate::planning::analysis) fn try_detach_config_from_coarse(
    roots: &mut BTreeMap<CandidateRootKey, InstallCandidate>,
    file_lower: &str,
    size: u64,
) -> bool
{
    let Some((parent, _)) = file_lower.rsplit_once('/') else
    {
        return false;
    };
    let mut emptied: Option<CandidateRootKey> = None;
    let mut detached = false;
    for (key, candidate) in roots.iter_mut()
    {
        let owns = candidate
            .file_paths
            .iter()
            .any(|file| normalize_path(file).to_ascii_lowercase() == file_lower);
        if !owns || candidate.source_root.eq_ignore_ascii_case(parent)
        {
            continue;
        }
        candidate
            .file_paths
            .retain(|file| normalize_path(file).to_ascii_lowercase() != file_lower);
        candidate.file_count = candidate.file_count.saturating_sub(1);
        candidate.total_bytes = candidate.total_bytes.saturating_sub(size);
        if candidate.file_paths.is_empty()
        {
            emptied = Some(key.clone());
        }
        detached = true;
        break;
    }
    // A candidate the config was the only file of has nothing left to
    // install; kept, the planner split it around the plugin's root into the
    // loose files beside it, and a readme installed as a ModLoader mod.
    if let Some(key) = emptied
    {
        roots.remove(&key);
    }
    return detached;
}

/// The destination strategy an existing candidate already uses for a source
/// folder. A config discovered later in that folder joins the folder's plan
/// instead of creating a second root that the planner then has to absorb.
pub(in crate::planning::analysis) fn matching_candidate_strategy(
    roots: &BTreeMap<CandidateRootKey, InstallCandidate>,
    source: &str,
) -> Option<TargetStrategy>
{
    return roots
        .values()
        .find(|candidate| candidate.source_root == source)
        .map(|candidate| candidate.target.clone());
}

/// Whether a file in the same folder as `file_lower` has a matching name.
pub(in crate::planning::analysis) fn has_file_beside(entries: &[PackageEntry], file_lower: &str, matches: impl Fn(&str) -> bool) -> bool
{
    let Some((folder, _)) = file_lower.rsplit_once('/') else
    {
        return false;
    };
    return entries.iter().filter(|entry| !entry.is_dir).any(|entry| {
        let path = normalize_path(&entry.path).to_ascii_lowercase();
        return path.rsplit_once('/').is_some_and(|(other, name)| other == folder && matches(name));
    });
}
