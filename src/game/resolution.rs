// check-test-coverage: allow-untested The resolution cases are exercised together by the resolution tests through `resolve_game_at`.
//! Resolving an install root to a game: a compiled adapter, an external package's game, an ambiguity, or nothing.

use super::GameId;
use crate::capabilities::package_store::{PackageOutcome, PackageSet};
use crate::model::{DoctorProfile, RuntimeKind, StrategyConcern, StrategyId};
use crate::prelude::{AppError, CodecId, Path, PathBuf, Serialize, fs, log_warn, normalize_path};

/// The four ways a game root resolves. `Resolved` carries the open game id
/// whether a compiled adapter or an external package supplies the behavior;
/// `MissingAdapter` is a known game id whose package/adapter the host does not
/// have; `Unknown` is a root nothing recognizes.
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
/// package, compiled adapter or external, matches through its declared
/// discovery spec. A root no loaded package claims is `Unknown`; removing a
/// package removes its compiled game's recognition rather than leaving
/// compiled marker behavior behind. More than one match is reported as
/// ambiguous.
// multi-match-resolution: game root resolution
pub(crate) fn resolve_game_at(root: &Path, packages: &PackageSet) -> GameResolution
{
    let mut matched: Vec<GameId> = Vec::new();
    let mut matched_packages = 0usize;
    for record in packages.records()
    {
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            continue;
        };
        let Some(resolved) = packages.resolved(&record.id) else
        {
            continue;
        };
        if super::discovery::package_matched_install(&resolved, root).is_none()
        {
            continue;
        }
        matched_packages = matched_packages.saturating_add(1);
        if !matched.contains(&package.game)
        {
            matched.push(package.game.clone());
        }
    }
    if matched_packages == 0
    {
        return GameResolution::Unknown;
    }
    if matched_packages == 1
    {
        return GameResolution::Resolved(matched[0].clone());
    }
    return GameResolution::Ambiguous(matched);
}

/// Refuse a root that matches more than one game. Commands address one game's
/// records, saves and install; silently choosing the first match would write
/// the wrong adapter's behavior. `games` still lists ambiguous roots.
// ambiguity-guard: ensure_unambiguous_root
pub(crate) fn ensure_unambiguous_root(root: &Path) -> Result<(), crate::prelude::AppError>
{
    let Some(packages) = super::discovery::platform_packages() else
    {
        return Ok(());
    };
    if let GameResolution::Ambiguous(games) = resolve_game_at(root, packages.as_ref())
    {
        return Err(ambiguous_root_error(root, &games));
    }
    return Ok(());
}

fn ambiguous_root_error(root: &Path, games: &[GameId]) -> crate::prelude::AppError
{
    let names: Vec<&str> = games.iter().map(GameId::as_str).collect();
    return crate::prelude::AppError::Usage(format!(
        "game folder {} matches more than one game ({}); it is ambiguous, so select a folder belonging to one game",
        root.display(),
        names.join(", ")
    ));
}

/// Resolve a known game id against the compiled adapters and loaded packages:
/// a compiled adapter or a package declaring the game resolves it; otherwise
/// the game has no adapter loaded.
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

/// A root resolved once for one operation: the compiled install (if any) and
/// the loaded external packages whose discovery spec claims the root. Callers
/// that need several pieces of game data ask this context instead of
/// rediscovering the root and reloading packages per helper.
// resolution-context: GameContext
pub(crate) struct GameContext
{
    pub(crate) root: PathBuf,
    pub(crate) install: Option<super::GameInstall>,
    pub(crate) external_packages: Vec<crate::capabilities::package_store::LoadedPackage>,
    ambiguous: Vec<GameId>,
    compiled_package: std::cell::OnceCell<Option<crate::capabilities::package_store::LoadedPackage>>,
    placement_spec: std::cell::OnceCell<Result<Option<crate::capabilities::package_store::PlacementSpec>, String>>,
}

impl GameContext
{
    pub(crate) fn resolve(root: &Path) -> Self
    {
        if !root.is_dir()
        {
            return Self::empty(root);
        }
        let Some(packages) = super::discovery::platform_packages() else
        {
            return Self::empty(root);
        };
        return Self::resolve_with_packages(root, packages.as_ref());
    }

    // multi-match-resolution: context resolution
    pub(super) fn resolve_with_packages(root: &Path, packages: &PackageSet) -> Self
    {
        let mut compiled_installs = Vec::new();
        let mut external_packages = Vec::new();
        let mut matched_games: Vec<GameId> = Vec::new();
        let mut matched_packages = 0usize;
        for record in packages.records()
        {
            let PackageOutcome::Loaded(package) = &record.outcome else
            {
                continue;
            };
            let Some(resolved) = packages.resolved(&record.id) else
            {
                continue;
            };
            let Some((game_root, executable)) =
                super::discovery::package_matched_install(&resolved, root)
            else
            {
                continue;
            };
            matched_packages = matched_packages.saturating_add(1);
            if !matched_games.contains(&resolved.game)
            {
                matched_games.push(resolved.game.clone());
            }
            if resolved.is_compiled_adapter()
            {
                if let Some(install) = super::discovery::install_from_package(
                    &resolved,
                    &game_root,
                    &executable,
                    root,
                )
                {
                    compiled_installs.push(install);
                }
            }
            else
            {
                external_packages.push(resolved);
            }
        }
        if matched_packages > 1
        {
            return Self {
                root: root.to_path_buf(),
                install: None,
                external_packages: Vec::new(),
                ambiguous: matched_games,
                compiled_package: std::cell::OnceCell::new(),
                placement_spec: std::cell::OnceCell::new(),
            };
        }
        return Self {
            root: root.to_path_buf(),
            install: compiled_installs.into_iter().next(),
            external_packages,
            ambiguous: Vec::new(),
            compiled_package: std::cell::OnceCell::new(),
            placement_spec: std::cell::OnceCell::new(),
        };
    }

    fn empty(root: &Path) -> Self
    {
        return Self {
            root: root.to_path_buf(),
            install: None,
            external_packages: Vec::new(),
            ambiguous: Vec::new(),
            compiled_package: std::cell::OnceCell::new(),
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
        if let Some(install) = &self.install
        {
            return GameResolution::Resolved(install.adapter.clone());
        }
        if let Some(external) = self.external_packages.first()
        {
            return GameResolution::Resolved(external.game.clone());
        }
        return GameResolution::Unknown;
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

    /// The loaded package that accompanies this context's compiled adapter,
    /// loaded at most once per operation.
    pub(crate) fn compiled_package(&self) -> Option<&crate::capabilities::package_store::LoadedPackage>
    {
        return self
            .compiled_package
            .get_or_init(|| {
                self.install
                    .as_ref()
                    .and_then(|install| load_package_for_game(&install.adapter))
            })
            .as_ref();
    }

    pub(crate) fn compiled_adopt_spec(&self) -> Option<crate::capabilities::package_store::AdoptSpec>
    {
        return self.compiled_package().and_then(|package| package.adopt.clone());
    }

    /// Game metadata and integration ids the loaded package declares, for the
    /// compiled adapter's package or a matching external package.
    pub(crate) fn metadata(
        &self,
    ) -> Option<&crate::capabilities::package_store::GameMetadataSpec>
    {
        if self.install.is_some()
        {
            return self.compiled_package()?.metadata.as_ref();
        }
        return self
            .external_packages
            .iter()
            .find_map(|package| package.metadata.as_ref());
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

    /// The package-declared doctor family for this game, when loaded.
    pub(crate) fn doctor_profile(&self) -> Option<DoctorProfile>
    {
        return self
            .metadata()
            .and_then(|metadata| metadata.doctor_profile.clone());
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

    /// Whether the game uses the San Andreas-style ModLoader runtime mechanics
    /// (ModLoader profiles/priorities, CLEO layout, compatibility catalog).
    pub(crate) fn has_modloader_runtime(&self) -> bool
    {
        return self
            .metadata()
            .and_then(|metadata| metadata.modloader_runtime)
            .unwrap_or(false);
    }

    pub(crate) fn game_display_name(&self) -> String
    {
        if let Some(name) = self.metadata().and_then(|metadata| metadata.name.clone())
        {
            return name;
        }
        return self
            .external_packages
            .first()
            .map(|package| package.game.as_str().to_string())
            .unwrap_or_else(|| "game".to_string());
    }

    /// Whether any game (compiled install or loaded external package) is
    /// resolved for this context.
    pub(crate) fn has_resolved_game(&self) -> bool
    {
        if self.install.is_some()
        {
            return self.compiled_package().is_some();
        }
        return !self.external_packages.is_empty();
    }

    /// The game identity reported for this context: the loaded package's open
    /// game id when one matched, else the external package's open game id.
    pub(crate) fn game_identity(&self) -> Option<String>
    {
        if self.install.is_some()
        {
            return self
                .compiled_package()
                .map(|package| package.game.as_str().to_string());
        }
        return self
            .external_install()
            .map(|external| external.game.as_str().to_string());
    }

    /// Game executable names the resolved packages declare in `discovery.toml`.
    pub(crate) fn package_executables(&self) -> Vec<String>
    {
        let mut names: Vec<String> = Vec::new();
        if self.install.is_some()
            && let Some(discovery) = self
                .compiled_package()
                .and_then(|package| package.discovery.as_ref())
        {
            names.extend(discovery.executables.iter().cloned());
        }
        for package in &self.external_packages
        {
            if let Some(discovery) = package.discovery.as_ref()
            {
                names.extend(discovery.executables.iter().cloned());
            }
        }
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

    /// Loader file names the resolved packages declare in `discovery.toml`.
    pub(crate) fn package_loaders(&self) -> Vec<String>
    {
        let mut names: Vec<String> = Vec::new();
        if self.install.is_some()
            && let Some(discovery) = self
                .compiled_package()
                .and_then(|package| package.discovery.as_ref())
        {
            names.extend(discovery.loaders.iter().cloned());
        }
        for package in &self.external_packages
        {
            if let Some(discovery) = package.discovery.as_ref()
            {
                names.extend(discovery.loaders.iter().cloned());
            }
        }
        names.sort();
        names.dedup();
        return names;
    }

    /// Executable plugin modules the loaded package declares.
    pub(crate) fn plugins_spec(
        &self,
    ) -> Option<&crate::capabilities::package_store::PluginsSpec>
    {
        if self.install.is_some()
        {
            return self.compiled_package()?.plugins.as_ref();
        }
        return self
            .external_packages
            .iter()
            .find_map(|package| package.plugins.as_ref());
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
        let package = if self.install.is_some()
        {
            let package = self.compiled_package()?;
            package
                .strategies
                .as_ref()
                .is_some_and(|spec| {
                    spec.strategies.iter().any(|strategy| {
                        strategy.concern == concern && strategy.id == *strategy_id
                    })
                })
                .then_some(package)?
        }
        else
        {
            self.external_packages.iter().find(|package| {
                package.strategies.as_ref().is_some_and(|spec| {
                    spec.strategies.iter().any(|strategy| {
                        strategy.concern == concern && strategy.id == *strategy_id
                    })
                })
            })?
        };
        let declaration = package.strategies.as_ref()?.strategies.iter().find(|strategy| {
            strategy.concern == concern && strategy.id == *strategy_id
        })?;
        return package
            .plugins
            .as_ref()?
            .plugins
            .iter()
            .find(|plugin| plugin.id == declaration.plugin);
    }

    /// Runtime-layer infrastructure checklist declared by the loaded package.
    pub(crate) fn infrastructure_spec(
        &self,
    ) -> Option<&crate::capabilities::package_store::InfrastructureSpec>
    {
        if self.install.is_some()
        {
            return self.compiled_package()?.infrastructure.as_ref();
        }
        return self
            .external_packages
            .iter()
            .find_map(|package| package.infrastructure.as_ref());
    }

    fn declared_placement_spec(
        &self,
    ) -> Option<&crate::capabilities::package_store::PlacementSpec>
    {
        if self.install.is_some()
        {
            return self.compiled_package()?.placement.as_ref();
        }
        return self
            .external_packages
            .iter()
            .find_map(|package| package.placement.as_ref());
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
    /// the loaded package's readme vocabulary when present, else the compiled
    /// adapter vocabulary.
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
        let package = if self.install.is_some()
        {
            self.compiled_package()
        }
        else
        {
            self.external_packages
                .iter()
                .find(|package| package.deployment.is_some())
        };
        let spec = package.and_then(|package| package.deployment.as_ref())?;
        return Some(spec.strategy.clone());
    }

    /// Conflict policy for this game, from package conflicts policy (path when
    /// none is declared).
    pub(crate) fn conflict_strategy(&self) -> crate::game::ConflictStrategy
    {
        let package = if self.install.is_some()
        {
            self.compiled_package()
        }
        else
        {
            self.external_packages
                .iter()
                .find(|package| package.conflicts.is_some())
        };
        if let Some(spec) = package.and_then(|package| package.conflicts.as_ref())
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
            .and_then(|spec| spec.runtime_for_kind(RuntimeKind::Modloader))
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

    /// Content compatibility rules the loaded package declares, for the
    /// compiled adapter's package or a matching external package.
    pub(crate) fn compatibility(
        &self,
    ) -> Option<&crate::capabilities::package_store::CompatibilitySpec>
    {
        if self.install.is_some()
        {
            return self.compiled_package()?.compatibility.as_ref();
        }
        return self
            .external_packages
            .iter()
            .find_map(|package| package.compatibility.as_ref());
    }

    /// Content hazard rules the loaded package declares, for the compiled
    /// adapter's package or a matching external package.
    pub(crate) fn hazards_spec(
        &self,
    ) -> Option<&crate::capabilities::package_store::HazardsSpec>
    {
        if self.install.is_some()
        {
            return self.compiled_package()?.hazards.as_ref();
        }
        return self
            .external_packages
            .iter()
            .find_map(|package| package.hazards.as_ref());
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

    /// Readme loader vocabulary the loaded package declares, for the compiled
    /// adapter's package or a matching external package.
    pub(crate) fn readme_spec(
        &self,
    ) -> Option<&crate::capabilities::package_store::ReadmeSpec>
    {
        if self.install.is_some()
        {
            return self.compiled_package()?.readme.as_ref();
        }
        return self
            .external_packages
            .iter()
            .find_map(|package| package.readme.as_ref());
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

    /// Whether a file name is one of this game's save files, using the loaded
    /// package's save specification.
    pub(crate) fn is_save_file_name(&self, name: &str) -> bool
    {
        let package = if self.install.is_some()
        {
            self.compiled_package()
        }
        else
        {
            self.external_packages
                .iter()
                .find(|package| package.saves.is_some())
        };
        let Some(spec) = package.and_then(|package| package.saves.as_ref()) else
        {
            return false;
        };
        if let Some(crate::game::SaveStrategy::Custom(strategy_text)) = &spec.strategy
        {
            let Ok(strategy_id) = StrategyId::parse(strategy_text) else
            {
                return false;
            };
            let Some(plugin) = self.strategy_plugin(StrategyConcern::Saves, &strategy_id) else
            {
                return false;
            };
            if !plugin.declares_operation(crate::capabilities::PluginOperation::ResolveSaves)
            {
                return false;
            }
            return crate::workspace::match_save_name_with_plugin(
                plugin,
                &self.root,
                &strategy_id,
                name,
            )
            .is_ok_and(|(matches, _)| return matches);
        }
        return spec.matches_file_name(name);
    }

    /// Whether a file name belongs to the player's profile/user-data files
    /// written beside saves, using package content rules.
    pub(crate) fn is_user_data_file_name(&self, name: &str) -> bool
    {
        if self.is_save_file_name(name)
        {
            return true;
        }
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

    /// Guidance for an add-on pack that must be listed in the game's pack list
    /// before the game loads it, from loaded package compatibility rules.
    pub(crate) fn add_on_pack_registration_reason(&self, path: &str) -> Option<String>
    {
        let spec = self.compatibility()?;
        let addon = spec.addon_packs.as_ref()?;
        let folder = super::content_guidance::addon_package_folder(path)?;
        return Some(format!(
            "add-on DLC folder `{folder}`: copy it under mods/{}/ (or insert `{folder}/dlc.rpf` with OpenIV), then add `<item>dlcpacks:/{folder}/</item>` to dlclist.xml with OpenIV",
            addon.official_folder
        ));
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
        let Some(folder) = super::content_guidance::addon_package_folder(path) else
        {
            return false;
        };
        return !game_root.join(&addon.official_folder).join(folder).is_dir();
    }

    pub(crate) fn has_compiled_adapter(&self) -> bool
    {
        return self.install.is_some();
    }

    /// The external-package install at this context's root, when no compiled
    /// adapter claims it.
    pub(crate) fn external_install(&self) -> Option<ExternalInstall>
    {
        if self.is_ambiguous()
        {
            return None;
        }
        for package in &self.external_packages
        {
            let Some((game_root, executable)) =
                super::discovery::package_matched_install(package, &self.root)
            else
            {
                continue;
            };
            if !super::discovery::matching_installs(&game_root).is_empty()
            {
                continue;
            }
            let variants = external_variants(package, &executable);
            return Some(ExternalInstall {
                game: package.game.clone(),
                display_name: external_display_name(package),
                root: game_root,
                executable,
                variants,
            });
        }
        return None;
    }

    pub(crate) fn component_rules(&self) -> Vec<crate::capabilities::package_store::PackageComponentRule>
    {
        if self.install.is_some()
        {
            return self
                .compiled_package()
                .and_then(|package| package.components.as_ref())
                .map(|components| components.rules.clone())
                .unwrap_or_default();
        }
        return self
            .external_packages
            .iter()
            .find_map(|package| package.components.as_ref())
            .map(|components| components.rules.clone())
            .unwrap_or_default();
    }

    pub(crate) fn bootstrap_spec(&self) -> Option<crate::capabilities::package_store::BootstrapSpec>
    {
        if self.install.is_some()
        {
            return self.compiled_package()?.bootstrap.clone();
        }
        return self
            .external_packages
            .iter()
            .find_map(|package| package.bootstrap.clone());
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
        return self
            .external_packages
            .iter()
            .find_map(|package| package.diagnostics.clone());
    }

    pub(crate) fn load_order_spec(&self) -> Option<crate::capabilities::package_store::LoadOrderSpec>
    {
        if self.install.is_some()
        {
            return self.compiled_package()?.load_order.clone();
        }
        return self
            .external_packages
            .iter()
            .find_map(|package| package.load_order.clone());
    }

    pub(crate) fn save_spec(&self) -> Option<crate::prelude::SaveSpec>
    {
        if self.install.is_some()
        {
            return self.compiled_package()?.saves.clone();
        }
        return self
            .external_packages
            .iter()
            .find_map(|package| package.saves.clone());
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
        if self.install.is_some()
        {
            return self
                .compiled_package()
                .and_then(|package| package.dependencies.as_ref())
                .map(|spec| spec.dependencies.as_slice())
                .unwrap_or(&[]);
        }
        return self
            .external_packages
            .iter()
            .find_map(|package| package.dependencies.as_ref())
            .map(|spec| spec.dependencies.as_slice())
            .unwrap_or(&[]);
    }

    /// Runtime log tails the loaded package declares for `last-run`, when it
    /// declares any.
    pub(crate) fn runtime_logs(
        &self,
    ) -> Option<Vec<crate::capabilities::package_store::RuntimeLogSpec>>
    {
        if self.install.is_some()
        {
            let diagnostics = self.compiled_package()?.diagnostics.as_ref()?;
            return (!diagnostics.runtime_logs.is_empty()).then(|| diagnostics.runtime_logs.clone());
        }
        for package in &self.external_packages
        {
            let Some(diagnostics) = &package.diagnostics else
            {
                continue;
            };
            if !diagnostics.runtime_logs.is_empty()
            {
                return Some(diagnostics.runtime_logs.clone());
            }
        }
        return None;
    }

    pub(crate) fn launch_spec(&self) -> Option<crate::capabilities::package_store::LaunchSpec>
    {
        if self.install.is_some()
        {
            return self
                .compiled_package()
                .and_then(|package| package.launch.clone());
        }
        return self
            .external_packages
            .iter()
            .find_map(|package| package.launch.clone());
    }

    pub(crate) fn adopt_spec(&self) -> Option<crate::capabilities::package_store::AdoptSpec>
    {
        return self
            .external_packages
            .iter()
            .find_map(|package| package.adopt.clone());
    }

    pub(crate) fn external_codec_ids(&self) -> Vec<CodecId>
    {
        let mut ids = Vec::new();
        for package in &self.external_packages
        {
            let Some(spec) = &package.codecs else
            {
                continue;
            };
            for external in &spec.codecs
            {
                ids.push(external.id.clone());
            }
        }
        return ids;
    }
}

/// Loaded external packages whose discovery spec claims `root`, without
/// checking compiled adapters.
fn load_matching_external_packages(root: &Path) -> Vec<crate::capabilities::package_store::LoadedPackage>
{
    let Ok(package_roots) = crate::capabilities::platform_package_roots() else
    {
        return Vec::new();
    };
    let Ok(packages) = crate::capabilities::load_packages(&package_roots) else
    {
        return Vec::new();
    };
    let mut matching = Vec::new();
    for record in packages.records()
    {
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            continue;
        };
        if package.is_compiled_adapter()
        {
            continue;
        }
        let Some(resolved) = packages.resolved(&record.id) else
        {
            continue;
        };
        if super::discovery::package_matched_install(&resolved, root).is_some()
        {
            matching.push(resolved);
        }
    }
    return matching;
}

/// Loaded external packages whose discovery spec claims `root`. Empty when a
/// compiled adapter claims the root or no package matches.
fn external_packages_for_root(root: &Path) -> Vec<crate::capabilities::package_store::LoadedPackage>
{
    if !super::discovery::matching_installs(root).is_empty()
    {
        return Vec::new();
    }
    return load_matching_external_packages(root);
}

// multi-match-resolution: compiled package lookup
fn load_package_for_game(
    game: &GameId,
) -> Option<crate::capabilities::package_store::LoadedPackage>
{
    let package_roots = crate::capabilities::platform_package_roots().ok()?;
    let packages = crate::capabilities::load_packages(&package_roots).ok()?;
    let matching: Vec<&str> = packages
        .records()
        .iter()
        .filter_map(|record| {
            let PackageOutcome::Loaded(package) = &record.outcome else
            {
                return None;
            };
            return (package.is_compiled_adapter() && package.game == *game)
                .then_some(record.id.as_str());
        })
        .collect();
    if matching.len() == 1
    {
        return packages.resolved(matching[0]);
    }
    return None;
}

/// Whether `root` is a game install this manager can recognize: a compiled
/// adapter match whose adapter package is loaded, or a game a loaded external
/// package declares.
pub(crate) fn game_root_is_recognized(root: &Path) -> bool
{
    let Ok(package_roots) = crate::capabilities::platform_package_roots() else
    {
        return false;
    };
    let Ok(packages) = crate::capabilities::load_packages(&package_roots) else
    {
        return false;
    };
    return game_root_is_recognized_with_packages(root, &packages);
}

/// As `game_root_is_recognized`, with the package registry supplied by the
/// caller.
pub(crate) fn game_root_is_recognized_with_packages(root: &Path, packages: &PackageSet) -> bool
{
    let compiled = super::discovery::matching_installs_with_packages(root, packages);
    if !compiled.is_empty()
    {
        return compiled.iter().any(|install| {
            return packages.records().iter().any(|record| {
                return matches!(
                    &record.outcome,
                    PackageOutcome::Loaded(package)
                        if package.is_compiled_adapter() && package.game == install.adapter
                );
            });
        });
    }
    return !external_packages_for_root(root).is_empty();
}

/// Shared readme runtime vocabulary declared by loaded non-game packages.
/// Used when no game package resolves for a folder, so generic runtime step
/// names still work without a compiled adapter table.
pub(crate) fn shared_readme_runtime_steps(
) -> &'static [crate::capabilities::package_store::RuntimeStepSpec]
{
    static STEPS: std::sync::OnceLock<Vec<crate::capabilities::package_store::RuntimeStepSpec>> =
        std::sync::OnceLock::new();
    return STEPS.get_or_init(|| {
        let mut steps = Vec::new();
        let Ok(roots) = crate::capabilities::platform_package_roots() else
        {
            return steps;
        };
        let Ok(packages) = crate::capabilities::load_packages(&roots) else
        {
            return steps;
        };
        for record in packages.records()
        {
            let PackageOutcome::Loaded(package) = &record.outcome else
            {
                continue;
            };
            if package.discovery.is_some() || package.is_compiled_adapter()
            {
                continue;
            }
            let Some(readme) = &package.readme else
            {
                continue;
            };
            for step in &readme.runtime_steps
            {
                if !steps.contains(step)
                {
                    steps.push(step.clone());
                }
            }
        }
        return steps;
    });
}

/// Shared readme target-to-source hints declared by loaded non-game packages.
/// Used when no game package resolves for a folder.
pub(crate) fn shared_readme_source_hints(
) -> &'static [crate::capabilities::package_store::SourceHintSpec]
{
    static HINTS: std::sync::OnceLock<Vec<crate::capabilities::package_store::SourceHintSpec>> =
        std::sync::OnceLock::new();
    return HINTS.get_or_init(|| {
        let mut hints = Vec::new();
        let Ok(roots) = crate::capabilities::platform_package_roots() else
        {
            return hints;
        };
        let Ok(packages) = crate::capabilities::load_packages(&roots) else
        {
            return hints;
        };
        for record in packages.records()
        {
            let PackageOutcome::Loaded(package) = &record.outcome else
            {
                continue;
            };
            if package.discovery.is_some() || package.is_compiled_adapter()
            {
                continue;
            }
            let Some(readme) = &package.readme else
            {
                continue;
            };
            for hint in &readme.source_hints
            {
                if !hints.contains(hint)
                {
                    hints.push(hint.clone());
                }
            }
        }
        return hints;
    });
}

/// The external-package install at `root`, when no compiled adapter claims it.
pub(crate) fn external_install_for_root(root: &Path) -> Option<ExternalInstall>
{
    return GameContext::resolve(root).external_install();
}

/// Package-defined content component rules for the game at `root`, when no
/// compiled adapter claims the root.
pub(crate) fn external_component_rules_for_root(
    root: &Path,
) -> Vec<crate::capabilities::package_store::PackageComponentRule>
{
    return GameContext::resolve(root).component_rules();
}

/// The bootstrap checks a loaded external package declares for the game at
/// `root`, when no compiled adapter claims the root.
pub(crate) fn external_bootstrap_spec_for_root(
    root: &Path,
) -> Option<crate::capabilities::package_store::BootstrapSpec>
{
    return GameContext::resolve(root).bootstrap_spec();
}

/// The doctor checks a loaded external package declares for the game at
/// `root`, when no compiled adapter claims the root.
pub(crate) fn external_diagnostics_spec_for_root(
    root: &Path,
) -> Option<crate::capabilities::package_store::DiagnosticsSpec>
{
    return GameContext::resolve(root).diagnostics_spec();
}

/// The saves specification a loaded external package declares for the game at
/// `root`, when no compiled adapter claims the root.
pub(crate) fn external_save_spec_for_root(root: &Path) -> Option<crate::prelude::SaveSpec>
{
    return GameContext::resolve(root).save_spec();
}

/// One launchable variant of an external-package game.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct ExternalVariant
{
    pub(crate) id: String,
    pub(crate) display_name: String,
    pub(crate) executables: Vec<String>,
    pub(crate) episodes: Vec<String>,
    pub(crate) strategies: super::StrategySelection,
}

/// An install recognized from a loaded external package's discovery spec.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ExternalInstall
{
    pub(crate) game: GameId,
    /// The package's `game.toml` display name, or the game id when it declares none.
    pub(crate) display_name: String,
    pub(crate) root: PathBuf,
    pub(crate) executable: String,
    pub(crate) variants: Vec<ExternalVariant>,
}

fn external_display_name(package: &crate::capabilities::package_store::LoadedPackage) -> String
{
    return package
        .metadata
        .as_ref()
        .and_then(|metadata| metadata.name.clone())
        .unwrap_or_else(|| package.game.as_str().to_string());
}

fn external_variants(package: &crate::capabilities::package_store::LoadedPackage, executable: &str) -> Vec<ExternalVariant>
{
    let strategies = super::StrategySelection::for_package(package);
    if let Some(spec) = &package.variants
    {
        return spec
            .variants
            .iter()
            .map(|variant| ExternalVariant {
                id: variant.id.clone(),
                display_name: variant.display_name.clone(),
                executables: variant.executables.clone(),
                episodes: variant.episodes.clone(),
                strategies: strategies.clone(),
            })
            .collect();
    }
    return vec![ExternalVariant {
        id: package.game.as_str().to_string(),
        display_name: package.game.as_str().to_string(),
        executables: vec![executable.to_string()],
        episodes: Vec::new(),
        strategies,
    }];
}

/// Discover external-package games under each root and one level below it,
/// mirroring the bounded search `discover_installs` uses. Compiled adapters
/// take precedence: a root a compiled adapter claims is not reported here.
// multi-match-resolution: external install discovery
pub(crate) fn discover_external_installs(
    roots: &[PathBuf],
    packages: &PackageSet,
) -> Vec<ExternalInstall>
{
    let mut found: Vec<ExternalInstall> = Vec::new();
    for root in roots
    {
        let mut candidates = vec![root.clone()];
        if let Ok(entries) = fs::read_dir(root)
        {
            for entry in entries.filter_map(|entry| entry.ok())
            {
                if entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false)
                {
                    candidates.push(entry.path());
                }
            }
        }
        for candidate in candidates
        {
            if !super::discovery::matching_installs(&candidate).is_empty()
                || matches!(resolve_game_at(&candidate, packages), GameResolution::Ambiguous(_))
            {
                continue;
            }
            for record in packages.records()
            {
                let PackageOutcome::Loaded(package) = &record.outcome else
                {
                    continue;
                };
                if package.is_compiled_adapter()
                {
                    continue;
                }
                let Some(resolved) = packages.resolved(&record.id) else
                {
                    continue;
                };
                let Some((game_root, executable)) =
                    super::discovery::package_matched_install(&resolved, &candidate)
                else
                {
                    continue;
                };
                if !super::discovery::matching_installs(&game_root).is_empty()
                {
                    continue;
                }
                let variants = external_variants(&resolved, &executable);
                let install = ExternalInstall {
                    game: resolved.game.clone(),
                    display_name: external_display_name(&resolved),
                    root: game_root,
                    executable,
                    variants,
                };
                if !found.contains(&install)
                {
                    found.push(install);
                }
            }
        }
    }
    found.sort_by(|left, right| left.game.cmp(&right.game).then(left.root.cmp(&right.root)));
    return found;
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
