// check-test-coverage: allow-untested The resolution cases are exercised together by the resolution tests through `resolve_game_at`.
//! Resolving an install root to a game: the one a loaded package claims it for, an ambiguity, or nothing.

use crate::capabilities::installs::{ambiguous_root_error, claiming_games, matching_installs};
use super::GameId;
use crate::capabilities::package_store::{PackageOutcome, PackageSet, RuntimeStepSpec, SourceHintSpec, platform_packages};
use crate::model::{RuntimeCapability, StrategyConcern, StrategyId};
use crate::prelude::{AppError, Path, PathBuf, log_warn, normalize_path};

/// The four ways a game root resolves. `Resolved` carries the open game id the
/// claiming package declares; `MissingAdapter` is a known game id whose package
/// the host does not have; `Unknown` is a root nothing recognizes.
#[derive(Clone, Debug, PartialEq, Eq)]
// resolution-outcome: GameResolution
pub(crate) enum GameResolution
{
    Resolved(GameId),
    Ambiguous(Vec<GameId>),
    MissingAdapter(GameId),
    Unknown,
}

/// Resolve the game at `root` using the loaded package registry: every loaded
/// package, bundled or added by the user, matches through its declared
/// discovery spec. A root no loaded package claims is `Unknown`; removing a
/// package removes its game's recognition. More than one match is reported as
/// ambiguous.
// multi-match-resolution: game root resolution
pub(crate) fn resolve_game_at(root: &Path, packages: &PackageSet) -> GameResolution
{
    return GameContext::resolve_with_packages(root, packages).resolution();
}

/// Refuse a root that matches more than one game. Commands address one game's
/// records, saves and install; silently choosing the first match would write
/// the wrong adapter's behavior. `games` still lists ambiguous roots.
// ambiguity-guard: ensure_unambiguous_root
pub(crate) fn ensure_unambiguous_root(root: &Path) -> Result<(), crate::prelude::AppError>
{
    let Some(packages) = platform_packages() else
    {
        return Ok(());
    };
    if let GameResolution::Ambiguous(games) = resolve_game_at(root, &packages)
    {
        return Err(ambiguous_root_error(root, &games));
    }
    return Ok(());
}

/// Resolve a known game id against the loaded packages: a package declaring the
/// game resolves it; otherwise the game has no adapter loaded.
pub(crate) fn resolve_game_id(game: &GameId, packages: &PackageSet) -> GameResolution
{
    let loaded = packages.records().iter().any(|record| {
        matches!(&record.outcome, PackageOutcome::Loaded(package) if package.game == *game)
    });
    if loaded
    {
        return GameResolution::Resolved(game.clone());
    }
    return GameResolution::MissingAdapter(game.clone());
}

/// A root resolved once for one operation: the install found there and the
/// loaded package that claims it. Callers that need several pieces of game data
/// ask this context instead of rediscovering the root and reloading packages
/// per helper. Where a package came from (bundled, configured or installed by
/// the user) makes no difference here.
// resolution-context: GameContext
pub(crate) struct GameContext
{
    pub(crate) root: PathBuf,
    pub(crate) install: Option<super::GameInstall>,
    /// The package that claims the root, with its dependencies resolved.
    package: Option<crate::capabilities::package_store::LoadedPackage>,
    ambiguous: Vec<GameId>,
    /// The package set the root was resolved with; everything this context
    /// answers comes from it, whatever happens to the package files meanwhile.
    packages: PackageSet,
    placement_spec: std::cell::OnceCell<Result<Option<crate::capabilities::package_store::PlacementSpec>, String>>,
}

impl GameContext
{
    pub(crate) fn resolve(root: &Path) -> Self
    {
        let packages = platform_packages().unwrap_or_default();
        if !root.is_dir()
        {
            return Self::unresolved(root, &packages);
        }
        return Self::resolve_with_packages(root, &packages);
    }

    // multi-match-resolution: context resolution
    pub(super) fn resolve_with_packages(root: &Path, packages: &PackageSet) -> Self
    {
        let unresolved = Self::unresolved(root, packages);
        let mut matched = matching_installs(root, packages);
        if matched.len() > 1
        {
            return Self {
                ambiguous: claiming_games(&matched),
                ..unresolved
            };
        }
        let Some((package, install)) = matched.pop() else
        {
            return unresolved;
        };
        return Self {
            install: Some(install),
            package: Some(package),
            ..unresolved
        };
    }

    fn unresolved(root: &Path, packages: &PackageSet) -> Self
    {
        return Self {
            root: root.to_path_buf(),
            install: None,
            package: None,
            ambiguous: Vec::new(),
            packages: packages.clone(),
            placement_spec: std::cell::OnceCell::new(),
        };
    }

    /// Whether more than one loaded package claims this context's root.
    pub(crate) fn is_ambiguous(&self) -> bool
    {
        return !self.ambiguous.is_empty();
    }

    /// The game ids whose packages claim this ambiguous root, in package order.
    pub(crate) fn ambiguous_games(&self) -> &[GameId]
    {
        return &self.ambiguous;
    }

    /// The resolution this context represents: one game, an ambiguity or nothing.
    pub(crate) fn resolution(&self) -> GameResolution
    {
        if self.is_ambiguous()
        {
            return GameResolution::Ambiguous(self.ambiguous.clone());
        }
        return match &self.package
        {
            Some(package) => GameResolution::Resolved(package.game.clone()),
            None => GameResolution::Unknown,
        };
    }

    /// The ambiguity refusal for a caller that cannot safely pick one game.
    pub(crate) fn ambiguity_error(&self) -> Option<AppError>
    {
        if !self.is_ambiguous()
        {
            return None;
        }
        return Some(ambiguous_root_error(&self.root, &self.ambiguous));
    }

    /// Refuse an ambiguous root for a caller that cannot safely pick one game.
    pub(crate) fn ensure_unambiguous(&self) -> Result<(), AppError>
    {
        return match self.ambiguity_error()
        {
            Some(err) => Err(err),
            None => Ok(()),
        };
    }

    /// Game metadata and integration ids the loaded package declares.
    pub(crate) fn metadata(
        &self,
    ) -> Option<&crate::capabilities::package_store::GameMetadataSpec>
    {
        return self.game_package()?.metadata.as_ref();
    }

    pub(crate) fn nexus_domain(&self) -> Option<&str>
    {
        return self.metadata()?.nexus.as_deref();
    }

    pub(crate) fn vortex_game(&self) -> Option<&str>
    {
        return self.metadata()?.vortex.as_deref();
    }

    /// Placement guidance lines the loaded package declares for the game panel.
    pub(crate) fn placement_rules(&self) -> Vec<String>
    {
        return self
            .metadata()
            .map(|metadata| metadata.placement_rules.clone())
            .unwrap_or_default();
    }

    /// Whether the loaded package says OpenIV `.oiv` scaffolding applies.
    pub(crate) fn has_openiv_scaffold_use(&self) -> bool
    {
        return self
            .metadata()
            .and_then(|metadata| metadata.openiv_scaffold)
            .unwrap_or(false);
    }

    /// Package-declared OpenIV `assembly.xml` target name.
    pub(crate) fn openiv_target(&self) -> Option<&str>
    {
        return self
            .metadata()
            .and_then(|metadata| metadata.openiv_target.as_deref());
    }

    /// Package-declared game display name for OpenIV scaffold instructions.
    pub(crate) fn openiv_game_name(&self) -> Option<&str>
    {
        return self
            .metadata()
            .and_then(|metadata| metadata.openiv_game_name.as_deref());
    }

    /// Package-declared content extensions copied by default into an OpenIV
    /// package scaffold.
    pub(crate) fn openiv_extensions(&self) -> &[String]
    {
        return self
            .metadata()
            .map(|metadata| metadata.openiv_extensions.as_slice())
            .unwrap_or(&[]);
    }

    /// The archive the loaded package suggests as an OpenIV export's target.
    pub(crate) fn openiv_archive(&self) -> Option<&str>
    {
        return self
            .metadata()
            .and_then(|metadata| metadata.openiv_archive.as_deref());
    }

    /// Extensions of the archives an OpenIV export may target, as the loaded
    /// package declares them.
    pub(crate) fn openiv_archive_extensions(&self) -> &[String]
    {
        return self
            .metadata()
            .map(|metadata| metadata.openiv_archive_extensions.as_slice())
            .unwrap_or(&[]);
    }


    /// Whether the game has official online services, from package metadata.
    pub(crate) fn has_online_services(&self) -> bool
    {
        return self
            .metadata()
            .and_then(|metadata| metadata.online_services)
            .unwrap_or(false);
    }

    /// Verified offline launch arguments for a single-player managed launch,
    /// from package metadata.
    pub(crate) fn verified_offline_launch_arguments(&self) -> Vec<String>
    {
        return self
            .metadata()
            .map(|metadata| metadata.offline_launch_args.clone())
            .unwrap_or_default();
    }

    /// Whether the game's package declares a loader that reads each mod from a
    /// folder of its own and orders the folders by priority.
    pub(crate) fn has_folder_loader(&self) -> bool
    {
        return self
            .infrastructure_spec()
            .and_then(|spec| return spec.runtime_with(RuntimeCapability::FolderPriorities))
            .is_some();
    }

    /// Whether the game's package declares any loader or script runtime.
    pub(crate) fn has_declared_runtimes(&self) -> bool
    {
        return self.infrastructure_spec().is_some_and(|spec| return !spec.runtimes.is_empty());
    }

    pub(crate) fn game_display_name(&self) -> String
    {
        if let Some(name) = self.metadata().and_then(|metadata| metadata.name.clone())
        {
            return name;
        }
        return self
            .game_identity()
            .unwrap_or_else(|| "game".to_string());
    }

    /// Whether one game is resolved for this context.
    pub(crate) fn has_resolved_game(&self) -> bool
    {
        return self.package.is_some();
    }

    /// The open game id the claiming package declares.
    pub(crate) fn game_identity(&self) -> Option<String>
    {
        return self
            .game_package()
            .map(|package| package.game.as_str().to_string());
    }

    /// Game executable names the resolved package declares in `discovery.toml`.
    pub(crate) fn package_executables(&self) -> Vec<String>
    {
        let mut names: Vec<String> = self
            .game_package()
            .and_then(|package| package.discovery.as_ref())
            .map(|discovery| discovery.executables.clone())
            .unwrap_or_default();
        names.sort();
        names.dedup();
        return names;
    }

    /// Launch strategy resolved from the loaded package's `launch.toml`, the
    /// same policy file launch execution reads.
    pub(crate) fn launch_strategy(&self) -> Option<crate::game::LaunchStrategy>
    {
        return self.launch_spec()?.strategy.clone();
    }

    /// Loader file names the resolved package declares in `discovery.toml`.
    pub(crate) fn package_loaders(&self) -> Vec<String>
    {
        let mut names: Vec<String> = self
            .game_package()
            .and_then(|package| package.discovery.as_ref())
            .map(|discovery| discovery.loaders.clone())
            .unwrap_or_default();
        names.sort();
        names.dedup();
        return names;
    }

    /// Executable plugin modules the loaded package declares.
    pub(crate) fn plugins_spec(
        &self,
    ) -> Option<&crate::capabilities::package_store::PluginsSpec>
    {
        return self.game_package()?.plugins.as_ref();
    }

    /// The package-declared plugin that implements `operation`, when one is
    /// loaded for this game context.
    pub(crate) fn plugin_for_operation(
        &self,
        operation: crate::capabilities::PluginOperation,
    ) -> Option<&crate::capabilities::package_store::ExternalPluginSpec>
    {
        return self
            .plugins_spec()?
            .plugins
            .iter()
            .find(|plugin| {
                return plugin
                    .operations
                    .iter()
                    .any(|declared| declared == operation.id());
            });
    }

    /// The plugin that executes a package-contributed strategy for `concern`
    /// and `strategy_id`, as resolved from the active package and its
    /// dependencies. A built-in strategy has no plugin and returns `None`.
    pub(crate) fn strategy_plugin(
        &self,
        concern: StrategyConcern,
        strategy_id: &StrategyId,
    ) -> Option<&crate::capabilities::package_store::ExternalPluginSpec>
    {
        return self.game_package()?.strategy_plugin(concern, strategy_id);
    }

    /// The package that describes this context's game, with its dependencies
    /// resolved. `None` when no loaded package claims the root, or several do.
    pub(crate) fn game_package(&self) -> Option<&crate::capabilities::package_store::LoadedPackage>
    {
        return self.package.as_ref();
    }

    /// The content category rules for this game's files, in the order a file is
    /// tried against them. A folder no package claims has the shared ones.
    pub(crate) fn content_category_rules(&self) -> Vec<crate::model::ContentCategoryRule>
    {
        return self.packages.content_category_rules(self.game_package());
    }

    /// The shapes a mod for this game may have, in the order they are tried. A folder no package
    /// claims has the shared ones.
    pub(crate) fn shape_rules(&self) -> Vec<crate::model::PackageShapeRule>
    {
        return self.packages.shape_rules(self.game_package());
    }

    /// Runtime-layer infrastructure checklist declared by the loaded package.
    pub(crate) fn infrastructure_spec(
        &self,
    ) -> Option<&crate::capabilities::package_store::InfrastructureSpec>
    {
        return self.game_package()?.infrastructure.as_ref();
    }

    fn declared_placement_spec(
        &self,
    ) -> Option<&crate::capabilities::package_store::PlacementSpec>
    {
        return self.game_package()?.placement.as_ref();
    }

    fn resolved_placement_spec(
        &self,
    ) -> Result<Option<&crate::capabilities::package_store::PlacementSpec>, AppError>
    {
        let cached = self.placement_spec.get_or_init(|| {
            let Some(base) = self.declared_placement_spec() else
            {
                return Ok(None);
            };
            let Some(crate::game::PlacementStrategy::Custom(strategy_text)) = &base.strategy
            else
            {
                return Ok(Some(base.clone()));
            };
            let strategy_id = StrategyId::parse(strategy_text).map_err(|reason| {
                return format!("placement strategy `{strategy_text}`: {reason}");
            })?;
            let plugin = self
                .strategy_plugin(StrategyConcern::Placement, &strategy_id)
                .ok_or_else(|| {
                    return format!(
                        "placement strategy `{strategy_id}` has no plugin declared for the placement concern"
                    );
                })?;
            return crate::game_strategies::resolve_custom_placement_with_plugin(
                plugin,
                &self.root,
                &strategy_id,
                base,
            )
            .map(Some)
            .map_err(|err| return err.to_string());
        });
        return match cached
        {
            Ok(spec) => Ok(spec.as_ref()),
            Err(reason) => Err(AppError::Usage(reason.clone())),
        };
    }

    /// Placement data the loaded package declares, after any package-contributed
    /// placement strategy has resolved its policy for this game root.
    pub(crate) fn placement_spec(
        &self,
    ) -> Option<&crate::capabilities::package_store::PlacementSpec>
    {
        return self.resolved_placement_spec().ok().flatten();
    }

    /// Checked placement policy resolution: a package-contributed placement
    /// strategy whose plugin is missing or returns malformed data is refused.
    pub(crate) fn try_placement_spec(
        &self,
    ) -> Result<Option<&crate::capabilities::package_store::PlacementSpec>, AppError>
    {
        return self.resolved_placement_spec();
    }

    /// The placement strategy the loaded package's policy declares.
    pub(crate) fn placement_strategy(&self) -> Option<crate::game::PlacementStrategy>
    {
        return self.placement_spec()?.strategy.clone();
    }

    /// The game-relative root folder of the loaded package's loader
    /// destination, when its template names a folder.
    pub(crate) fn loader_destination_folder(&self) -> Option<String>
    {
        let spec = self.placement_spec()?;
        let key = spec.loader_destination.as_ref()?;
        let template = spec.destinations.get(key)?;
        return first_destination_folder(template);
    }

    /// The readme destination declared for a semantic role (`loader`, `script`,
    /// `scripts`, `plugins`), from package placement data.
    pub(crate) fn readme_target_for_role(&self, role: &str) -> Option<String>
    {
        let spec = self.placement_spec()?;
        let key = spec.readme_target_roles.get(role)?;
        return spec.readme_targets.get(key).cloned();
    }

    /// The destination kind whose folder matches a game-relative folder, from
    /// package placement data.
    pub(crate) fn destination_kind_for_folder(&self, folder: &str) -> Option<String>
    {
        let wanted = normalize_path(folder)
            .trim_matches('/')
            .split('/')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if wanted.is_empty()
        {
            return None;
        }
        let spec = self.placement_spec()?;
        for (key, template) in &spec.destinations
        {
            if first_destination_folder(template).is_some_and(|name| return name == wanted)
            {
                return Some(key.as_str().to_string());
            }
        }
        for (key, target) in &spec.readme_targets
        {
            let lower = normalize_path(target).trim_matches('/').to_ascii_lowercase();
            if lower == wanted || lower.starts_with(&format!("{wanted}/"))
            {
                return Some(key.as_str().to_string());
            }
        }
        return None;
    }

    /// The destination map produced by executing the loaded package's
    /// placement strategy against its policy.
    pub(crate) fn placement_map(&self) -> Option<crate::game::DestinationMap>
    {
        let spec = match self.try_placement_spec()
        {
            Ok(spec) => spec?,
            Err(err) =>
            {
                log_warn!("{err}");
                return None;
            }
        };
        let strategy = spec.strategy.clone()?;
        return Some(crate::game_strategies::resolve_placement(strategy, spec));
    }

    /// The game-relative destination a readme line spells out as a path, using
    /// the loaded package's readme vocabulary.
    pub(crate) fn readme_path_target(&self, line: &str) -> Option<PathBuf>
    {
        return self
            .placement_map()?
            .readme_path_target(&self.root, line);
    }

    /// How a run materializes files for this game, from package deployment
    /// policy.
    pub(crate) fn deployment_strategy(&self) -> Option<crate::game::DeploymentStrategy>
    {
        let spec = self.game_package()?.deployment.as_ref()?;
        return Some(spec.strategy.clone());
    }

    /// Conflict policy for this game, from package conflicts policy (path when
    /// none is declared).
    pub(crate) fn conflict_strategy(&self) -> crate::game::ConflictStrategy
    {
        if let Some(spec) = self.game_package().and_then(|package| package.conflicts.as_ref())
        {
            return spec.strategy.clone();
        }
        return crate::game::ConflictStrategy::Path;
    }

    /// Whether a target under a mod folder is a shared game resource this
    /// game's conflict strategy merges by record.
    pub(crate) fn has_game_resource_file_merge(&self, target: &str) -> bool
    {
        let Some(runtime) = self
            .infrastructure_spec()
            .and_then(|spec| spec.runtime_with(RuntimeCapability::FolderPriorities))
        else
        {
            return false;
        };
        return crate::game_strategies::has_game_resource_file_merge_in_folder(
            self.conflict_strategy(),
            &runtime.folder,
            target,
        );
    }

    /// Content compatibility rules the loaded package declares.
    pub(crate) fn compatibility(
        &self,
    ) -> Option<&crate::capabilities::package_store::CompatibilitySpec>
    {
        return self.game_package()?.compatibility.as_ref();
    }

    /// Content hazard rules the loaded package declares.
    pub(crate) fn hazards_spec(
        &self,
    ) -> Option<&crate::capabilities::package_store::HazardsSpec>
    {
        return self.game_package()?.hazards.as_ref();
    }

    /// The manual-payload rule for one extension from the loaded package's
    /// `compatibility.toml`.
    pub(crate) fn manual_payload_rule(&self, extension: &str) -> Option<(&str, &str)>
    {
        let spec = self.compatibility()?;
        let lower = extension.to_ascii_lowercase();
        return spec
            .manual_payloads
            .iter()
            .find(|rule| rule.extensions.iter().any(|known| known == &lower))
            .map(|rule| (rule.tool.as_str(), rule.reason.as_str()));
    }

    /// Readme loader vocabulary the loaded package declares.
    pub(crate) fn readme_spec(
        &self,
    ) -> Option<&crate::capabilities::package_store::ReadmeSpec>
    {
        return self.game_package()?.readme.as_ref();
    }

    /// Runtime steps to look for in readme text: the resolved game's, or the
    /// vocabulary the loaded non-game packages share when no game resolves.
    pub(crate) fn readme_runtime_steps(&self) -> &[RuntimeStepSpec]
    {
        return match self.readme_spec()
        {
            Some(spec) => &spec.runtime_steps,
            None => &self.packages.shared_readme().runtime_steps,
        };
    }

    /// Target-to-source hints for readme lines, from the same place as
    /// `readme_runtime_steps`.
    pub(crate) fn readme_source_hints(&self) -> &[SourceHintSpec]
    {
        return match self.readme_spec()
        {
            Some(spec) => &spec.source_hints,
            None => &self.packages.shared_readme().source_hints,
        };
    }

    /// Whether a lowercased readme rules out this game's loader layout.
    pub(crate) fn readme_loader_ruled_out(&self, lower: &str) -> bool
    {
        if let Some(spec) = self.readme_spec()
        {
            if spec
                .loader_veto_phrases
                .iter()
                .any(|phrase| lower.contains(phrase))
            {
                return true;
            }
            if !spec
                .loader_free_phrases
                .iter()
                .any(|phrase| lower.contains(phrase))
            {
                return false;
            }
            let mut rest = lower.to_string();
            for phrase in &spec.loader_free_phrases
            {
                rest = rest.replace(phrase, " ");
            }
            return !spec.loader_names.iter().any(|name| rest.contains(name));
        }
        return false;
    }

    /// Whether a readme line names this game's loader folder.
    pub(crate) fn readme_loader_named(&self, line: &str) -> bool
    {
        let lower = line.to_ascii_lowercase();
        let Some(spec) = self.readme_spec() else
        {
            return false;
        };
        return spec.loader_names.iter().any(|name| lower.contains(name));
    }

    /// This game's save rules with their strategy resolved, or `None` when its
    /// package declares none.
    pub(crate) fn save_matcher(
        &self,
    ) -> Result<Option<crate::capabilities::SaveMatcher<'_>>, AppError>
    {
        let Some(spec) = self.game_package().and_then(|package| package.saves.as_ref()) else
        {
            return Ok(None);
        };
        return crate::capabilities::SaveMatcher::resolve(spec).map(Some);
    }

    /// Whether a file name is one of this game's save files, using the loaded
    /// package's save specification. A save strategy that cannot say is an
    /// error, not `false`: the caller decides whether to refuse or to show it.
    pub(crate) fn is_save_file_name(&self, name: &str) -> Result<bool, AppError>
    {
        return match self.save_matcher()?
        {
            Some(matcher) => matcher.matches_file_name(&self.root, name),
            None => Ok(false),
        };
    }

    /// Whether the package's content rules name a file as player data written
    /// beside saves. The saves themselves are the save strategy's to name.
    pub(crate) fn is_declared_user_data_name(&self, name: &str) -> bool
    {
        let Some(spec) = self.compatibility() else
        {
            return false;
        };
        let lower = name.to_ascii_lowercase();
        return spec
            .content
            .user_data_suffixes
            .iter()
            .any(|suffix| lower.ends_with(suffix))
            || spec.content.user_data_names.iter().any(|known| known == &lower)
            || spec
                .content
                .user_data_prefixes
                .iter()
                .any(|prefix| lower.starts_with(prefix));
    }

    /// The asset family an extension belongs to from the loaded package's
    /// compatibility content rules. More than one claiming family is an
    /// ambiguity, not a first-family win.
    // multi-match-resolution: asset family lookup
    pub(crate) fn asset_family(&self, extension: &str) -> Option<&str>
    {
        let spec = self.compatibility()?;
        let lower = extension.to_ascii_lowercase();
        let mut found: Option<&str> = None;
        for family in &spec.content.asset_families
        {
            if family.extensions.iter().any(|known| known == &lower)
            {
                let ambiguous = found.is_some();
                if ambiguous
                {
                    return None;
                }
                found = Some(family.family.as_str());
            }
        }
        return found;
    }

    /// Whether an extension names an installer package a tool applies, from
    /// the loaded package's compatibility rules.
    pub(crate) fn is_installer_package_extension(&self, extension: &str) -> bool
    {
        let Some(spec) = self.compatibility() else
        {
            return false;
        };
        let lower = extension.to_ascii_lowercase();
        return spec
            .installer_package_extensions
            .iter()
            .any(|known| known == &lower);
    }

    /// Extensions of the installer packages the game's tools apply.
    pub(crate) fn installer_package_extensions(&self) -> &[String]
    {
        return self
            .compatibility()
            .map(|spec| return spec.installer_package_extensions.as_slice())
            .unwrap_or(&[]);
    }

    /// Whether a path ends in the extension of an installer package.
    pub(crate) fn is_installer_package_path(&self, path: &str) -> bool
    {
        return path
            .rsplit_once('.')
            .is_some_and(|(_, extension)| return self.is_installer_package_extension(extension));
    }

    /// Guidance for an add-on pack that must be listed in the game's pack list
    /// before the game loads it, from loaded package compatibility rules.
    pub(crate) fn add_on_pack_registration_reason(&self, path: &str) -> Option<String>
    {
        let spec = self.compatibility()?;
        let addon = spec.addon_packs.as_ref()?;
        let pack = super::content_guidance::addon_package_folder(path, addon)?;
        return Some(addon.message_for(&pack));
    }

    /// Whether a copied add-on pack still needs a pack-list entry, from loaded
    /// package compatibility rules.
    pub(crate) fn needs_pack_listing(&self, game_root: &Path, path: &str) -> bool
    {
        let Some(spec) = self.compatibility() else
        {
            return false;
        };
        let Some(addon) = spec.addon_packs.as_ref() else
        {
            return false;
        };
        let Some(folder) = super::content_guidance::addon_package_folder(path, addon) else
        {
            return false;
        };
        return !game_root.join(&addon.official_folder).join(folder).is_dir();
    }

    pub(crate) fn component_rules(&self) -> Vec<crate::capabilities::package_store::PackageComponentRule>
    {
        return self
            .game_package()
            .and_then(|package| package.components.as_ref())
            .map(|components| components.rules.clone())
            .unwrap_or_default();
    }

    pub(crate) fn bootstrap_spec(&self) -> Option<crate::capabilities::package_store::BootstrapSpec>
    {
        return self.game_package()?.bootstrap.clone();
    }

    /// Executable names the loaded package declares in `bootstrap.toml`.
    pub(crate) fn bootstrap_executable_names(&self) -> Vec<String>
    {
        let Some(spec) = self.bootstrap_spec() else
        {
            return Vec::new();
        };
        let mut names = Vec::new();
        for executable in &spec.executables
        {
            if !names.contains(&executable.path)
            {
                names.push(executable.path.clone());
            }
            for alternative in &executable.alternatives
            {
                if !names.contains(alternative)
                {
                    names.push(alternative.clone());
                }
            }
        }
        return names;
    }

    pub(crate) fn diagnostics_spec(&self) -> Option<crate::capabilities::package_store::DiagnosticsSpec>
    {
        return self.game_package()?.diagnostics.clone();
    }

    pub(crate) fn load_order_spec(&self) -> Option<crate::capabilities::package_store::LoadOrderSpec>
    {
        return self.game_package()?.load_order.clone();
    }

    pub(crate) fn save_spec(&self) -> Option<crate::prelude::SaveSpec>
    {
        return self.game_package()?.saves.clone();
    }

    /// Game-tree-relative folders where the loaded package says the game or
    /// its script runtime writes player data during play.
    pub(crate) fn game_tree_user_data_folders(&self) -> Vec<String>
    {
        return self
            .save_spec()
            .map(|spec| spec.game_tree_user_data_folders)
            .unwrap_or_default();
    }

    /// The load-order policy for this game: a package's `load-order.toml`, or
    /// the manager's generic profile ordering when none is loaded.
    pub(crate) fn load_order_strategy(&self) -> crate::game::LoadOrderStrategy
    {
        if let Some(spec) = self.load_order_spec()
        {
            return spec.strategy.clone();
        }
        return crate::game::LoadOrderStrategy::None;
    }

    /// Detection-only dependency catalog entries the loaded package declares.
    pub(crate) fn dependency_specs(
        &self,
    ) -> &[crate::capabilities::package_store::DependencySpec]
    {
        return self
            .game_package()
            .and_then(|package| package.dependencies.as_ref())
            .map(|spec| spec.dependencies.as_slice())
            .unwrap_or(&[]);
    }

    /// Runtime log tails the loaded package declares for `last-run`, when it
    /// declares any.
    pub(crate) fn runtime_logs(
        &self,
    ) -> Option<Vec<crate::capabilities::package_store::RuntimeLogSpec>>
    {
        let diagnostics = self.game_package()?.diagnostics.as_ref()?;
        return (!diagnostics.runtime_logs.is_empty()).then(|| diagnostics.runtime_logs.clone());
    }

    pub(crate) fn launch_spec(&self) -> Option<crate::capabilities::package_store::LaunchSpec>
    {
        return self.game_package()?.launch.clone();
    }

    /// How Special K is installed beside this game, when its package says so.
    pub(crate) fn special_k(&self) -> Option<crate::capabilities::package_store::SpecialKSpec>
    {
        return self.game_package()?.special_k.clone();
    }

    pub(crate) fn adopt_spec(&self) -> Option<crate::capabilities::package_store::AdoptSpec>
    {
        return self.game_package()?.adopt.clone();
    }
}

/// Whether `root` is a game install a loaded package recognizes.
pub(crate) fn game_root_is_recognized(root: &Path) -> bool
{
    let Some(packages) = platform_packages() else
    {
        return false;
    };
    return game_root_is_recognized_with_packages(root, &packages);
}

/// As `game_root_is_recognized`, with the package registry supplied by the
/// caller.
pub(crate) fn game_root_is_recognized_with_packages(root: &Path, packages: &PackageSet) -> bool
{
    return !matching_installs(root, packages).is_empty();
}

/// Package-defined content component rules for the game at `root`.
pub(crate) fn component_rules_for_root(
    root: &Path,
) -> Vec<crate::capabilities::package_store::PackageComponentRule>
{
    return GameContext::resolve(root).component_rules();
}

/// The saves specification the package of the game at `root` declares.
pub(crate) fn save_spec_for_root(root: &Path) -> Option<crate::prelude::SaveSpec>
{
    return GameContext::resolve(root).save_spec();
}

fn first_destination_folder(template: &str) -> Option<String>
{
    let normalized = template.replace('\\', "/");
    let first = normalized
        .trim_matches('/')
        .split('/')
        .next()?
        .split('{')
        .next()?
        .trim()
        .to_ascii_lowercase();
    if first.is_empty() || first == "."
    {
        return None;
    }
    return Some(first);
}
