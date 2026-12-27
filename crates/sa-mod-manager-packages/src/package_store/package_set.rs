//! The loaded packages, and what they say together about one game.

use super::{
    CompatibilitySpec, HazardRuleSpec, HazardsSpec, LaunchSpec,
    LoadedPackage, ManualPayloadRuleSpec, PackageOutcome, PackageRecord, PackageRoots,
    PackageSourceKind, PlacementSpec, dependency_ids, load_root, merge_adopt_dependencies,
    merge_bootstrap_dependencies, merge_codecs_dependencies, merge_components_dependencies,
    merge_context_rules_dependencies, merge_dependencies_dependencies, merge_diagnostics_dependencies,
    merge_discovery_dependencies, merge_infrastructure_dependencies, merge_metadata_dependencies,
    merge_plugins_dependencies, merge_readme_dependencies, merge_scalar_policy_dependencies,
    merge_shapes_dependencies, merge_special_k_dependencies, merge_tool_package_dependencies, merge_strategies_dependencies, merge_variants_dependencies,
    reject_unmet_dependencies,
    resolve_dependencies, resolve_strategy_declarations, claims, content_categories, host_values,
    runtime_identity, strategy_owners,
};
use crate::prelude::*;

/// The loaded package set, passed by value to the engines that use it. A clone
/// shares the records and the values the host built from them.
#[derive(Clone, Debug, Default)]
pub struct PackageSet
{
    pub(super) records: std::sync::Arc<Vec<PackageRecord>>,
    pub(super) host_values: std::sync::Arc<host_values::HostValues>,
}

impl PackageSet
{
    /// Every effective package record, sorted by package id.
    pub fn records(&self) -> &[PackageRecord]
    {
        return &self.records;
    }

    /// Loaded package ids in dependency order: a package follows everything it
    /// depends on. Ties are broken by id. `load_packages` rejects cycles, so
    /// every loaded package appears.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn dependency_order(&self) -> Vec<&PackageRecord>
    {
        let mut loaded: BTreeMap<&str, &PackageRecord> = BTreeMap::new();
        for record in self.records.iter()
        {
            if matches!(record.outcome, PackageOutcome::Loaded(_))
            {
                loaded.insert(record.id.as_str(), record);
            }
        }
        let mut ordered: Vec<&PackageRecord> = Vec::new();
        let mut emitted: BTreeSet<&str> = BTreeSet::new();
        while ordered.len() < loaded.len()
        {
            let mut progressed = false;
            for (id, record) in &loaded
            {
                if emitted.contains(id)
                {
                    continue;
                }
                let PackageOutcome::Loaded(package) = &record.outcome else
                {
                    continue;
                };
                let ready = dependency_ids(&package.depends).into_iter().all(|dependency| {
                    return !loaded.contains_key(dependency.as_str())
                        || emitted.contains(dependency.as_str());
                });
                if ready
                {
                    ordered.push(record);
                    emitted.insert(id);
                    progressed = true;
                }
            }
            if !progressed
            {
                break;
            }
        }
        return ordered;
    }

    /// The loaded package by id with its dependency packages' additive
    /// capability data resolved: dependency `hazards` rules are merged under
    /// the package's own rules, which win on id collisions. Dependency
    /// packages are not games (no discovery spec), so they never resolve a
    /// root on their own.
    pub fn resolved(&self, id: &str) -> Option<LoadedPackage>
    {
        let record = self.records.iter().find(|record| record.id == id)?;
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            return None;
        };
        let mut resolved = package.clone();
        resolved.hazards = self.effective_hazards(id, &mut BTreeSet::new());
        resolved.launch = self.effective_launch(id, &mut BTreeSet::new());
        resolved.compatibility = self.effective_compatibility(id, &mut BTreeSet::new());
        resolved.placement = self.effective_placement(id, &mut BTreeSet::new());
        resolved.saves = self.effective_saves(id, &mut BTreeSet::new());
        let dependencies = self.dependency_precedence(id);
        merge_metadata_dependencies(&mut resolved, &dependencies);
        merge_readme_dependencies(&mut resolved, &dependencies);
        merge_bootstrap_dependencies(&mut resolved, &dependencies);
        merge_diagnostics_dependencies(&mut resolved, &dependencies);
        merge_adopt_dependencies(&mut resolved, &dependencies);
        merge_components_dependencies(&mut resolved, &dependencies);
        merge_context_rules_dependencies(&mut resolved, &dependencies);
        merge_dependencies_dependencies(&mut resolved, &dependencies);
        merge_infrastructure_dependencies(&mut resolved, &dependencies);
        merge_variants_dependencies(&mut resolved, &dependencies);
        merge_codecs_dependencies(&mut resolved, &dependencies);
        merge_plugins_dependencies(&mut resolved, &dependencies);
        merge_strategies_dependencies(&mut resolved, &dependencies);
        strategy_owners::bind_save_strategy(&mut resolved);
        content_categories::merge_dependencies(&mut resolved, &dependencies);
        merge_shapes_dependencies(&mut resolved, &dependencies);
        merge_scalar_policy_dependencies(&mut resolved, &dependencies);
        merge_discovery_dependencies(&mut resolved, &dependencies);
        merge_special_k_dependencies(&mut resolved, &dependencies);
        merge_tool_package_dependencies(&mut resolved, &dependencies);
        return Some(resolved);
    }

    /// Dependency packages of `id` in precedence order: direct dependencies
    /// then their own dependencies, depth first, each loaded package once.
    fn dependency_precedence(&self, id: &str) -> Vec<LoadedPackage>
    {
        let mut ordered = Vec::new();
        let mut visited: BTreeSet<String> = BTreeSet::new();
        self.collect_dependency_packages(id, &mut visited, &mut ordered);
        return ordered;
    }

    /// How long the longest chain of dependencies below `id` is, so a package always has a greater
    /// depth than the packages it depends on. Loaded packages have no cyclic dependencies.
    pub(super) fn dependency_depth(&self, id: &str) -> usize
    {
        let Some(record) = self.records.iter().find(|record| return record.id == id) else
        {
            return 0;
        };
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            return 0;
        };
        return dependency_ids(&package.depends)
            .iter()
            .map(|dependency| return self.dependency_depth(dependency).saturating_add(1))
            .max()
            .unwrap_or(0);
    }

    /// Whether `id` depends on `other`, directly or through another package.
    pub(crate) fn builds_on(&self, id: &str, other: &str) -> bool
    {
        let Some(record) = self.records.iter().find(|record| return record.id == id) else
        {
            return false;
        };
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            return false;
        };
        return dependency_ids(&package.depends).iter().any(|dependency| {
            return dependency == other || self.builds_on(dependency, other);
        });
    }

    fn collect_dependency_packages(
        &self,
        id: &str,
        visited: &mut BTreeSet<String>,
        ordered: &mut Vec<LoadedPackage>,
    )
    {
        let Some(record) = self.records.iter().find(|record| record.id == id) else
        {
            return;
        };
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            return;
        };
        for dependency in dependency_ids(&package.depends)
        {
            if !visited.insert(dependency.clone())
            {
                continue;
            }
            let Some(dependency_record) = self.records.iter().find(|record| record.id == dependency)
            else
            {
                continue;
            };
            let PackageOutcome::Loaded(dependency_package) = &dependency_record.outcome else
            {
                continue;
            };
            ordered.push(dependency_package.clone());
            self.collect_dependency_packages(&dependency, visited, ordered);
        }
    }

    /// Dependency packages contribute additive save rules: fewer is more
    /// specific, so a dependency's folders or app id fill only fields the
    /// dependent package leaves empty, while suffixes, prefixes and snapshot
    /// inclusions are unioned.
    fn effective_saves(&self, id: &str, visiting: &mut BTreeSet<String>) -> Option<SaveSpec>
    {
        let record = self.records.iter().find(|record| record.id == id)?;
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            return None;
        };
        let declared = package.saves.is_some();
        let mut spec = package.saves.clone().unwrap_or_default();
        for dependency in dependency_ids(&package.depends)
        {
            if !visiting.insert(dependency.clone())
            {
                continue;
            }
            if let Some(dependency_saves) = self.effective_saves(&dependency, visiting)
            {
                if spec.strategy.is_none()
                {
                    spec.strategy = dependency_saves.strategy.clone();
                }
                for folder in dependency_saves.documents_folders
                {
                    if !spec.documents_folders.contains(&folder)
                    {
                        spec.documents_folders.push(folder);
                    }
                }
                for (variant, folders) in dependency_saves.variant_documents_folders
                {
                    if spec
                        .variant_documents_folders
                        .iter()
                        .any(|(known, _)| *known == variant)
                    {
                        continue;
                    }
                    spec.variant_documents_folders.push((variant, folders));
                }
                if spec.local_app_data_folder.is_none()
                {
                    spec.local_app_data_folder = dependency_saves.local_app_data_folder;
                }
                if spec.steam_app_id.is_none()
                {
                    spec.steam_app_id = dependency_saves.steam_app_id;
                }
                for suffix in dependency_saves.suffixes
                {
                    if !spec.suffixes.contains(&suffix)
                    {
                        spec.suffixes.push(suffix);
                    }
                }
                for prefix in dependency_saves.digit_prefixes
                {
                    if !spec.digit_prefixes.contains(&prefix)
                    {
                        spec.digit_prefixes.push(prefix);
                    }
                }
                for pair in dependency_saves.digit_prefix_suffixes
                {
                    if !spec.digit_prefix_suffixes.contains(&pair)
                    {
                        spec.digit_prefix_suffixes.push(pair);
                    }
                }
                for file in dependency_saves.snapshot_extra_files
                {
                    if !spec.snapshot_extra_files.contains(&file)
                    {
                        spec.snapshot_extra_files.push(file);
                    }
                }
                for pattern in dependency_saves.snapshot_extra_patterns
                {
                    if !spec.snapshot_extra_patterns.contains(&pattern)
                    {
                        spec.snapshot_extra_patterns.push(pattern);
                    }
                }
                for directory in dependency_saves.snapshot_directories
                {
                    if !spec.snapshot_directories.contains(&directory)
                    {
                        spec.snapshot_directories.push(directory);
                    }
                }
                for file in dependency_saves.snapshot_exclude_files
                {
                    if !spec.snapshot_exclude_files.contains(&file)
                    {
                        spec.snapshot_exclude_files.push(file);
                    }
                }
                for pattern in dependency_saves.snapshot_exclude_patterns
                {
                    if !spec.snapshot_exclude_patterns.contains(&pattern)
                    {
                        spec.snapshot_exclude_patterns.push(pattern);
                    }
                }
                for folder in dependency_saves.game_tree_user_data_folders
                {
                    if !spec.game_tree_user_data_folders.contains(&folder)
                    {
                        spec.game_tree_user_data_folders.push(folder);
                    }
                }
                spec.recursive |= dependency_saves.recursive;
            }
            visiting.remove(&dependency);
        }
        let empty = spec.strategy.is_none()
            && spec.documents_folders.is_empty()
            && spec.variant_documents_folders.is_empty()
            && spec.local_app_data_folder.is_none()
            && spec.steam_app_id.is_none()
            && spec.suffixes.is_empty()
            && spec.digit_prefixes.is_empty()
            && spec.digit_prefix_suffixes.is_empty()
            && spec.snapshot_extra_files.is_empty()
            && spec.snapshot_extra_patterns.is_empty()
            && spec.snapshot_directories.is_empty()
            && spec.snapshot_exclude_files.is_empty()
            && spec.snapshot_exclude_patterns.is_empty()
            && spec.game_tree_user_data_folders.is_empty()
            && !spec.recursive;
        if !declared && empty
        {
            return None;
        }
        return Some(spec);
    }

    /// Dependency packages contribute placement destinations the dependent
    /// package does not map itself, plus extra overlay folders and wrapper
    /// aliases; the dependent package's own mapping wins on key collisions.
    fn effective_placement(
        &self,
        id: &str,
        visiting: &mut BTreeSet<String>,
    ) -> Option<PlacementSpec>
    {
        let record = self.records.iter().find(|record| record.id == id)?;
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            return None;
        };
        let declared = package.placement.is_some();
        let mut strategy = package
            .placement
            .as_ref()
            .and_then(|spec| spec.strategy.clone());
        let mut destinations = package
            .placement
            .as_ref()
            .map(|spec| spec.destinations.clone())
            .unwrap_or_default();
        let mut overlay_folders = package
            .placement
            .as_ref()
            .map(|spec| spec.overlay_folders.clone())
            .unwrap_or_default();
        let mut root_aliases = package
            .placement
            .as_ref()
            .map(|spec| spec.root_aliases.clone())
            .unwrap_or_default();
        let mut root_phrases = package
            .placement
            .as_ref()
            .map(|spec| spec.root_phrases.clone())
            .unwrap_or_default();
        let mut game_directories = package
            .placement
            .as_ref()
            .map(|spec| spec.game_directories.clone())
            .unwrap_or_default();
        let mut readme_asset_folders = package
            .placement
            .as_ref()
            .map(|spec| spec.readme_asset_folders.clone())
            .unwrap_or_default();
        let mut readme_targets = package
            .placement
            .as_ref()
            .map(|spec| spec.readme_targets.clone())
            .unwrap_or_default();
        let mut readme_archive_targets = package
            .placement
            .as_ref()
            .map(|spec| spec.readme_archive_targets.clone())
            .unwrap_or_default();
        let mut keep_unknown_folders = package
            .placement
            .as_ref()
            .is_some_and(|spec| spec.keep_unknown_folders);
        let mut preserve_source_trees = package
            .placement
            .as_ref()
            .is_none_or(|spec| spec.preserve_source_trees);
        let mut runtime_providers = package
            .placement
            .as_ref()
            .map(|spec| spec.runtime_providers.clone())
            .unwrap_or_default();
        let mut runtime_requirements = package
            .placement
            .as_ref()
            .map(|spec| spec.runtime_requirements.clone())
            .unwrap_or_default();
        let mut loader_destination = package
            .placement
            .as_ref()
            .and_then(|spec| spec.loader_destination.clone());
        let mut apply_order = package
            .placement
            .as_ref()
            .map(|spec| spec.apply_order.clone())
            .unwrap_or_default();
        let mut routes = package
            .placement
            .as_ref()
            .map(|spec| spec.routes.clone())
            .unwrap_or_default();
        let mut destination_aliases = package
            .placement
            .as_ref()
            .map(|spec| spec.destination_aliases.clone())
            .unwrap_or_default();
        let mut readme_target_roles = package
            .placement
            .as_ref()
            .map(|spec| spec.readme_target_roles.clone())
            .unwrap_or_default();
        for dependency in dependency_ids(&package.depends)
        {
            if !visiting.insert(dependency.clone())
            {
                continue;
            }
            if let Some(dependency_placement) = self.effective_placement(&dependency, visiting)
            {
                if strategy.is_none()
                {
                    strategy = dependency_placement.strategy.clone();
                }
                for (destination, target) in dependency_placement.destinations
                {
                    destinations.entry(destination).or_insert(target);
                }
                for (route, destination) in dependency_placement.routes
                {
                    routes.entry(route).or_insert(destination);
                }
                for (alias, destination) in dependency_placement.destination_aliases
                {
                    destination_aliases.entry(alias).or_insert(destination);
                }
                for (role, key) in dependency_placement.readme_target_roles
                {
                    readme_target_roles.entry(role).or_insert(key);
                }
                for folder in dependency_placement.overlay_folders
                {
                    if !overlay_folders.contains(&folder)
                    {
                        overlay_folders.push(folder);
                    }
                }
                for alias in dependency_placement.root_aliases
                {
                    if !root_aliases.contains(&alias)
                    {
                        root_aliases.push(alias);
                    }
                }
                for phrase in dependency_placement.root_phrases
                {
                    if !root_phrases.contains(&phrase)
                    {
                        root_phrases.push(phrase);
                    }
                }
                for folder in dependency_placement.game_directories
                {
                    if !game_directories.contains(&folder)
                    {
                        game_directories.push(folder);
                    }
                }
                for folder in dependency_placement.readme_asset_folders
                {
                    if !readme_asset_folders.contains(&folder)
                    {
                        readme_asset_folders.push(folder);
                    }
                }
                for (key, target) in dependency_placement.readme_targets
                {
                    readme_targets.entry(key).or_insert(target);
                }
                for key in dependency_placement.readme_archive_targets
                {
                    if !readme_archive_targets.contains(&key)
                    {
                        readme_archive_targets.push(key);
                    }
                }
                keep_unknown_folders |= dependency_placement.keep_unknown_folders;
                preserve_source_trees &= dependency_placement.preserve_source_trees;
                for provider in dependency_placement.runtime_providers
                {
                    if !runtime_providers.contains(&provider)
                    {
                        runtime_providers.push(provider);
                    }
                }
                for (destination, requirement) in dependency_placement.runtime_requirements
                {
                    runtime_requirements.entry(destination).or_insert(requirement);
                }
                if loader_destination.is_none()
                {
                    loader_destination = dependency_placement.loader_destination;
                }
                if apply_order.is_empty() && !dependency_placement.apply_order.is_empty()
                {
                    apply_order = dependency_placement.apply_order;
                }
            }
            visiting.remove(&dependency);
        }
        if !declared
            && destinations.is_empty()
            && overlay_folders.is_empty()
            && root_aliases.is_empty()
            && root_phrases.is_empty()
            && game_directories.is_empty()
            && readme_asset_folders.is_empty()
            && readme_targets.is_empty()
            && readme_archive_targets.is_empty()
            && routes.is_empty()
            && destination_aliases.is_empty()
            && readme_target_roles.is_empty()
            && !keep_unknown_folders
        {
            return None;
        }
        return Some(PlacementSpec {
            strategy,
            destinations,
            overlay_folders,
            root_aliases,
            root_phrases,
            game_directories,
            readme_asset_folders,
            readme_targets,
            readme_archive_targets,
            keep_unknown_folders,
            preserve_source_trees,
            runtime_providers,
            runtime_requirements,
            loader_destination,
            apply_order,
            routes,
            destination_aliases,
            readme_target_roles,
        });
    }

    /// Dependency packages contribute additive compatibility rules: manual
    /// payload rules for extensions the dependent package has not claimed, and
    /// tool-step extension lists. Content flags and add-on layout remain the
    /// dependent package's own.
    fn effective_compatibility(
        &self,
        id: &str,
        visiting: &mut BTreeSet<String>,
    ) -> Option<CompatibilitySpec>
    {
        let record = self.records.iter().find(|record| record.id == id)?;
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            return None;
        };
        let declared = package.compatibility.is_some();
        let mut spec = package.compatibility.clone().unwrap_or_default();
        let mut seen_extensions: BTreeSet<String> = spec
            .manual_payloads
            .iter()
            .flat_map(|rule| rule.extensions.iter().cloned())
            .collect();
        for dependency in dependency_ids(&package.depends)
        {
            if !visiting.insert(dependency.clone())
            {
                continue;
            }
            if let Some(dependency_spec) = self.effective_compatibility(&dependency, visiting)
            {
                for rule in dependency_spec.manual_payloads
                {
                    let extensions: Vec<String> = rule
                        .extensions
                        .into_iter()
                        .filter(|extension| seen_extensions.insert(extension.clone()))
                        .collect();
                    if extensions.is_empty()
                    {
                        continue;
                    }
                    spec.manual_payloads.push(ManualPayloadRuleSpec {
                        extensions,
                        tool: rule.tool,
                        reason: rule.reason,
                    });
                }
                for extension in dependency_spec.installer_package_extensions
                {
                    if !spec.installer_package_extensions.contains(&extension)
                    {
                        spec.installer_package_extensions.push(extension);
                    }
                }
                for extension in dependency_spec.tool_step_extensions
                {
                    if !spec.tool_step_extensions.contains(&extension)
                    {
                        spec.tool_step_extensions.push(extension);
                    }
                }
                for family in dependency_spec.content.asset_families
                {
                    if let Some(existing) = spec
                        .content
                        .asset_families
                        .iter_mut()
                        .find(|known| known.family == family.family)
                    {
                        for extension in family.extensions
                        {
                            if !existing.extensions.contains(&extension)
                            {
                                existing.extensions.push(extension);
                            }
                        }
                    }
                    else
                    {
                        spec.content.asset_families.push(family);
                    }
                }
                for rule in dependency_spec.compatibility_rules
                {
                    if !spec
                        .compatibility_rules
                        .iter()
                        .any(|known| known.id == rule.id)
                    {
                        spec.compatibility_rules.push(rule);
                    }
                }
                for rule in dependency_spec.content.risk_rules
                {
                    if !spec
                        .content
                        .risk_rules
                        .iter()
                        .any(|known| known.id == rule.id)
                    {
                        spec.content.risk_rules.push(rule);
                    }
                }
                for value in dependency_spec.content.plugin_config_names
                {
                    if !spec.content.plugin_config_names.contains(&value)
                    {
                        spec.content.plugin_config_names.push(value);
                    }
                }
                for value in dependency_spec.content.script_replacement_suffixes
                {
                    if !spec.content.script_replacement_suffixes.contains(&value)
                    {
                        spec.content.script_replacement_suffixes.push(value);
                    }
                }
                for value in dependency_spec.content.image_replacement_suffixes
                {
                    if !spec.content.image_replacement_suffixes.contains(&value)
                    {
                        spec.content.image_replacement_suffixes.push(value);
                    }
                }
                for value in dependency_spec.content.wholesale_archive_suffixes
                {
                    if !spec.content.wholesale_archive_suffixes.contains(&value)
                    {
                        spec.content.wholesale_archive_suffixes.push(value);
                    }
                }
                if spec.content.image_replacement_folder.is_none()
                {
                    spec.content.image_replacement_folder =
                        dependency_spec.content.image_replacement_folder;
                }
            }
            visiting.remove(&dependency);
        }
        if !declared
            && spec.manual_payloads.is_empty()
            && spec.installer_package_extensions.is_empty()
            && spec.tool_step_extensions.is_empty()
            && spec.content.asset_families.is_empty()
            && spec.content.risk_rules.is_empty()
            && spec.content.plugin_config_names.is_empty()
            && spec.content.script_replacement_suffixes.is_empty()
            && spec.content.image_replacement_suffixes.is_empty()
            && spec.content.wholesale_archive_suffixes.is_empty()
            && spec.content.archive_extensions.is_empty()
            && spec.content.streamed_asset_extensions.is_empty()
            && spec.content.linkable_extensions.is_empty()
            && spec.content.copy_only_extensions.is_empty()
            && spec.content.text_data_extensions.is_empty()
            && spec.content.data_extensions.is_empty()
            && spec.content.executable_extensions.is_empty()
            && spec.content.loader_state_folders.is_empty()
            && spec.content.image_replacement_folder.is_none()
            && spec.compatibility_rules.is_empty()
        {
            return None;
        }
        return Some(spec);
    }

    fn effective_launch(&self, id: &str, visiting: &mut BTreeSet<String>) -> Option<LaunchSpec>
    {
        let record = self.records.iter().find(|record| record.id == id)?;
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            return None;
        };
        let mut launch = package.launch.clone().unwrap_or_default();
        for dependency in dependency_ids(&package.depends)
        {
            if !visiting.insert(dependency.clone())
            {
                continue;
            }
            if let Some(dependency_launch) = self.effective_launch(&dependency, visiting)
            {
                if launch.strategy.is_none()
                {
                    launch.strategy = dependency_launch.strategy.clone();
                }
                for program in dependency_launch.direct_programs
                {
                    if !launch.direct_programs.contains(&program)
                    {
                        launch.direct_programs.push(program);
                    }
                }
                // An order of preference is the package's whole list or the
                // dependency's, never the two interleaved.
                if launch.preferred_programs.is_empty()
                {
                    launch.preferred_programs = dependency_launch.preferred_programs;
                }
                for game in dependency_launch.platform_launcher_games
                {
                    if !launch.platform_launcher_games.contains(&game)
                    {
                        launch.platform_launcher_games.push(game);
                    }
                }
                for launcher in dependency_launch.platform_launchers
                {
                    let exists = launch.platform_launchers.iter().any(|known| {
                        known.program == launcher.program && known.folder == launcher.folder
                    });
                    if !exists
                    {
                        launch.platform_launchers.push(launcher);
                    }
                }
            }
            visiting.remove(&dependency);
        }
        if package.launch.is_none()
            && launch.direct_programs.is_empty()
            && launch.platform_launcher_games.is_empty()
            && launch.platform_launchers.is_empty()
        {
            return None;
        }
        return Some(launch);
    }

    fn effective_hazards(&self, id: &str, visiting: &mut BTreeSet<String>) -> Option<HazardsSpec>
    {
        let record = self.records.iter().find(|record| record.id == id)?;
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            return None;
        };
        let mut rules: Vec<HazardRuleSpec> = package
            .hazards
            .as_ref()
            .map(|spec| spec.rules.clone())
            .unwrap_or_default();
        let mut seen: BTreeSet<String> = rules.iter().map(|rule| rule.id.clone()).collect();
        for dependency in dependency_ids(&package.depends)
        {
            if !visiting.insert(dependency.clone())
            {
                continue;
            }
            if let Some(dependency_hazards) = self.effective_hazards(&dependency, visiting)
            {
                for rule in dependency_hazards.rules
                {
                    if seen.insert(rule.id.clone())
                    {
                        rules.push(rule);
                    }
                }
            }
            visiting.remove(&dependency);
        }
        if package.hazards.is_none() && rules.is_empty()
        {
            return None;
        }
        return Some(HazardsSpec { rules });
    }

    /// Find a loaded package by its open game id. More than one loaded
    /// package claiming the same game is ambiguous and returns `None`.
    // multi-match-resolution: package lookup by game
    #[cfg(test)]
    pub(crate) fn find_by_game(&self, game: &GameId) -> Option<&PackageRecord>
    {
        let mut found: Option<&PackageRecord> = None;
        for record in self.records.iter()
        {
            let PackageOutcome::Loaded(package) = &record.outcome else
            {
                continue;
            };
            if &package.game == game
            {
                let ambiguous = found.is_some();
                if ambiguous
                {
                    return None;
                }
                found = Some(record);
            }
        }
        return found;
    }
}

/// Load every package under configured, installed and bundled roots in
/// precedence order; a higher-precedence package shadows lower ones with the
/// same directory id.
pub fn load_packages(roots: &PackageRoots) -> Result<PackageSet, AppError>
{
    return Ok(judge_together(read_package_records(roots)?));
}

/// Every package on its own, before the packages are judged together.
pub(super) fn read_package_records(roots: &PackageRoots) -> Result<BTreeMap<String, PackageRecord>, AppError>
{
    let mut records = BTreeMap::new();
    for root in &roots.configured
    {
        load_root(PackageSourceKind::Configured, root, &mut records)?;
    }
    load_root(PackageSourceKind::Installed, &roots.installed, &mut records)?;
    load_root(PackageSourceKind::Bundled, &roots.bundled, &mut records)?;
    return Ok(records);
}

/// Reject the packages whose dependencies are not met or that claim what
/// another package claims.
pub(super) fn judge_together(mut records: BTreeMap<String, PackageRecord>) -> PackageSet
{
    resolve_dependencies(&mut records);
    runtime_identity::imply_capabilities_of_kind(&mut records);
    resolve_strategy_declarations(&mut records);
    // A package that does not work by itself keeps nothing from the others.
    while reject_unmet_dependencies(&mut records)
    {}
    claims::settle(&mut records);
    return PackageSet {
        records: std::sync::Arc::new(records.into_values().collect()),
        host_values: std::sync::Arc::default(),
    };
}
