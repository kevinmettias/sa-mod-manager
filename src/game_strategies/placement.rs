//! Placement strategy: where each target kind materializes for an adapter, and the placement guidance the game panel shows.

#[cfg(test)]
use crate::game::GameAdapterId;
use crate::prelude::TargetKind;
use std::path::{Path, PathBuf};

/// The placement strategy a variant's `StrategySelection.placement` id names.
/// Execution dispatches on this enum, never on the adapter identity, so the
/// strategy reported in `games` is the strategy that runs.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlacementStrategy
{
    ModLoader,
    GtaIvLoose,
    GtaVLoose,
    SaintsRowLoose,
}

#[cfg(test)]
impl PlacementStrategy
{
    pub(crate) const ALL: [PlacementStrategy; 4] = [
        PlacementStrategy::ModLoader,
        PlacementStrategy::GtaIvLoose,
        PlacementStrategy::GtaVLoose,
        PlacementStrategy::SaintsRowLoose,
    ];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            PlacementStrategy::ModLoader => "modloader",
            PlacementStrategy::GtaIvLoose => "gta-iv-loose",
            PlacementStrategy::GtaVLoose => "gta-v-loose",
            PlacementStrategy::SaintsRowLoose => "saints-row-loose",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|strategy| strategy.id() == id);
    }

    /// Where a target kind materializes under this placement strategy.
    pub(crate) fn target_root(self, kind: &TargetKind, game_root: &Path, package_id: &str) -> PathBuf
    {
        return match self
        {
            PlacementStrategy::ModLoader => gta_sa_target_root(kind, game_root, package_id),
            PlacementStrategy::GtaIvLoose => gta_iv_target_root(kind, game_root),
            PlacementStrategy::GtaVLoose => gta_v_target_root(kind, game_root),
            PlacementStrategy::SaintsRowLoose => game_root.to_path_buf(),
        };
    }

    /// Whether a package tree already belongs to this game's overlay layout,
    /// and where it lands.
    pub(crate) fn overlay_target(self, game_root: &Path, source: &str) -> Option<PathBuf>
    {
        return match self
        {
            PlacementStrategy::ModLoader => None,
            PlacementStrategy::GtaIvLoose => super::overlay::gta_iv_overlay_target(game_root, source),
            PlacementStrategy::GtaVLoose => super::overlay::gta_v_overlay_target(game_root, source),
            PlacementStrategy::SaintsRowLoose =>
            {
                super::overlay::saints_row_overlay_target(game_root, source)
            }
        };
    }

    /// Whether an unrecognised top-level payload folder keeps its own name
    /// under the game root instead of being flattened into the root.
    pub(crate) fn keeps_unknown_folders(self) -> bool
    {
        return matches!(self, PlacementStrategy::GtaIvLoose | PlacementStrategy::GtaVLoose);
    }
}

/// Presentation and scaffold strategies: the placement guidance the game panel
/// shows, and whether OpenIV `.oiv` scaffolding applies (RPF/IMG edits are
/// manual there).
#[cfg(test)]
impl GameAdapterId
{
    /// What the manager does with content for this adapter. The strings mirror
    /// `docs/gta-semantics.md`; the strategies themselves are the methods on
    /// this type.
    pub(crate) fn placement_rules(self) -> &'static [&'static str]
    {
        return match self
        {
            GameAdapterId::GtaSa => &[
                "Mod Loader content goes to modloader/<priority>_<mod>.",
                "CLEO scripts and their text/modules live under CLEO/.",
                "Root ASI and proxy DLLs are bootstrap actions and are never auto-applied.",
                "gta3.img edits are written through Mod Loader mirrors.",
            ],
            GameAdapterId::GtaIv => &[
                "ASI/plugins go to plugins/; scripts go to scripts/.",
                "Packages carrying update/, common/, pc/, platform/, TLAD/, TBoGT/, EFLC/ keep that tree.",
                "Proxy DLLs (dinput8, d3d9/vulkan) stay at the game root.",
                "RPF/IMG packages are gated for review; edit them with OpenIV, then import loose results.",
            ],
            GameAdapterId::GtaV => &[
                "ASI plugins and ScriptHookV loaders stay at the game root (ScriptHookV loads .asi there).",
                "ScriptHookVDotNet scripts (.net.dll) go to scripts/.",
                "Packages carrying update/, common/, platform/, x64/, mods/, lml/ keep that tree.",
                "RPF/DLC edits (update.rpf, dlcpacks) are gated for review; build a .oiv scaffold and apply it in OpenIV.",
            ],
            GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered => &[
                "Loose files are copied to the game root with a journal and backup.",
                "Packages carrying Mods/, packfiles/ or cache/ keep that tree (SR2 Juiced mods, SR3 archives, Remastered cache archives).",
                "VPP/xdelta/Juiced archive edits are not automated; a .vpp_pc replacement is gated for review and copied wholesale only after approval.",
            ],
        };
    }

    /// OpenIV `.oiv` scaffolding applies where RPF/IMG edits stay manual.
    pub(crate) fn has_openiv_scaffold_use(self) -> bool
    {
        return matches!(self, GameAdapterId::GtaIv | GameAdapterId::GtaV);
    }
}

/// Placement strategy: where a target kind materializes for one adapter.
/// GTA IV and GTA V route into their own loader layouts, Saints Row installs
/// loose content at the game root, and anything unrecognised keeps the
/// historical GTA SA placement so existing behaviour is unchanged.
#[cfg(test)]
impl GameAdapterId
{
    /// The placement strategy this adapter's selected `StrategySelection`
    /// names. Execution routes through it, so the strategy reported for a
    /// variant is the one that runs.
    pub(crate) fn placement_strategy(self) -> PlacementStrategy
    {
        let selected = self.strategy_selection().placement;
        return PlacementStrategy::from_id(&selected).unwrap_or_else(|| {
            crate::logging::log_warn!(
                "adapter {} selects unknown placement strategy `{selected}`; using its default",
                self.as_str()
            );
            return self.default_placement_strategy();
        });
    }

    fn default_placement_strategy(self) -> PlacementStrategy
    {
        return match self
        {
            GameAdapterId::GtaSa => PlacementStrategy::ModLoader,
            GameAdapterId::GtaIv => PlacementStrategy::GtaIvLoose,
            GameAdapterId::GtaV => PlacementStrategy::GtaVLoose,
            GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered => PlacementStrategy::SaintsRowLoose,
        };
    }

    pub(crate) fn target_root(
        self,
        kind: &TargetKind,
        game_root: &Path,
        package_id: &str,
    ) -> PathBuf
    {
        return self
            .placement_strategy()
            .target_root(kind, game_root, package_id);
    }
}

#[cfg(test)]
pub(super) fn gta_sa_target_root(kind: &TargetKind, game_root: &Path, package_id: &str) -> PathBuf
{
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
        // SA's ASI loaders read plugins from `scripts/` as well as beside the
        // executable; a readme that names the scripts folder means that one.
        TargetKind::Scripts => game_root.join("scripts"),
        TargetKind::Bootstrap | TargetKind::DirectManaged | TargetKind::Custom(_) =>
        {
            game_root.to_path_buf()
        }
    };
}

/// GTA IV placement: ASI/plug-ins live in `plugins/`, script mods in
/// `scripts/`, and proxy DLLs stay at the game root. There is no Mod Loader
/// equivalent.
#[cfg(test)]
pub(super) fn gta_iv_target_root(kind: &TargetKind, game_root: &Path) -> PathBuf
{
    return match kind
    {
        TargetKind::ModLoader | TargetKind::Asi | TargetKind::CleoPlugin | TargetKind::CleoModules =>
        {
            game_root.join("plugins")
        }
        TargetKind::Cleo | TargetKind::CleoText | TargetKind::CleoSaves => game_root.join("scripts"),
        TargetKind::Scripts => game_root.join("scripts"),
        TargetKind::Bootstrap | TargetKind::DirectManaged | TargetKind::Custom(_) => game_root.to_path_buf(),
    };
}

/// GTA V placement: ASI/plugins load from the game root (ScriptHookV), .NET
/// scripts load from `scripts/`, and packages that already carry a game tree
/// keep it.
#[cfg(test)]
pub(super) fn gta_v_target_root(kind: &TargetKind, game_root: &Path) -> PathBuf
{
    return match kind
    {
        TargetKind::Cleo | TargetKind::CleoText | TargetKind::CleoSaves | TargetKind::Scripts =>
        {
            game_root.join("scripts")
        }
        TargetKind::ModLoader
        | TargetKind::CleoPlugin
        | TargetKind::CleoModules
        | TargetKind::Asi
        | TargetKind::Bootstrap
        | TargetKind::DirectManaged
        | TargetKind::Custom(_) => game_root.to_path_buf(),
    };
}

/// Package-defined placement for a game with no compiled adapter: a
/// destination map from target kind key to a folder relative to the game
/// root. A kind the package does not map installs at the game root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DestinationMap
{
    destinations: std::collections::BTreeMap<crate::prelude::DestinationId, String>,
    overlay_folders: Vec<String>,
    root_aliases: Vec<String>,
    game_directories: Vec<String>,
    readme_asset_folders: Vec<String>,
    readme_targets: std::collections::BTreeMap<crate::prelude::DestinationId, String>,
    keep_unknown_folders: bool,
    preserve_source_trees: bool,
}

impl DestinationMap
{
    pub(crate) fn from_spec(spec: &crate::capabilities::package_store::PlacementSpec) -> Self
    {
        return Self {
            destinations: spec.destinations.clone(),
            overlay_folders: spec.overlay_folders.clone(),
            root_aliases: spec.root_aliases.clone(),
            game_directories: spec.game_directories.clone(),
            readme_asset_folders: spec.readme_asset_folders.clone(),
            readme_targets: spec.readme_targets.clone(),
            keep_unknown_folders: spec.keep_unknown_folders,
            preserve_source_trees: spec.preserve_source_trees,
        };
    }

    pub(crate) fn game_directories(&self) -> &[String]
    {
        return &self.game_directories;
    }

    pub(crate) fn readme_asset_folders(&self) -> &[String]
    {
        return &self.readme_asset_folders;
    }

    pub(crate) fn readme_target(&self, key: &str) -> Option<&str>
    {
        let key = crate::prelude::DestinationId::parse(key).ok()?;
        return self.readme_targets.get(&key).map(String::as_str);
    }

    /// Whether a package source already carries a game-tree prefix this
    /// placement declares (`update/...`, `Mods/...`) and where it lands.
    pub(crate) fn overlay_target(&self, game_root: &Path, source: &str) -> Option<PathBuf>
    {
        if !self.preserve_source_trees
        {
            return None;
        }
        if self.overlay_folders.is_empty() && self.root_aliases.is_empty()
        {
            return None;
        }
        let folders: Vec<&str> = self.overlay_folders.iter().map(String::as_str).collect();
        let aliases: Vec<&str> = self.root_aliases.iter().map(String::as_str).collect();
        return super::overlay::nested_overlay_target(game_root, source, &aliases, &folders);
    }

    pub(crate) fn keeps_unknown_folders(&self) -> bool
    {
        return self.keep_unknown_folders;
    }

    /// The game-relative destination a readme line spells out as a path, using
    /// this package's overlay folders and root aliases as its vocabulary.
    pub(crate) fn readme_path_target(&self, game_root: &Path, line: &str) -> Option<PathBuf>
    {
        let aliases: Vec<&str> = self.root_aliases.iter().map(String::as_str).collect();
        let folders: Vec<&str> = self.overlay_folders.iter().map(String::as_str).collect();
        return super::readme_path::absolute_path_target(game_root, line, &aliases, &folders);
    }

    pub(crate) fn target_root(&self, kind: &TargetKind, game_root: &Path, package_id: &str) -> PathBuf
    {
        let key = kind.to_string();
        return self
            .destination_target_root(&key, game_root, package_id)
            .unwrap_or_else(|| game_root.to_path_buf());
    }

    /// The destination for one placement key (a target kind name or a package
    /// component id), when the map declares it. `None` lets the caller fall
    /// back to the general target kind.
    pub(crate) fn destination_target_root(
        &self,
        key: &str,
        game_root: &Path,
        package_id: &str,
    ) -> Option<PathBuf>
    {
        let destination = self
            .destinations
            .get(&crate::prelude::DestinationId::parse(key).ok()?)?;
        let resolved = if destination.contains("{modloader_package}")
        {
            destination
                .replace("{package}", package_id)
                .replace(
                    "{modloader_package}",
                    &crate::settings::modloader_folder_name(package_id),
                )
        }
        else
        {
            destination.replace("{package}", package_id)
        };
        let trimmed = resolved.trim_matches('/');
        if trimmed.is_empty() || trimmed == "."
        {
            return Some(game_root.to_path_buf());
        }
        return Some(game_root.join(trimmed));
    }
}

/// The destination map an external package declares for `root`, loaded from
/// the platform package roots.
pub(crate) fn platform_destination_map_for_root(root: &Path) -> Option<DestinationMap>
{
    let roots = crate::capabilities::platform_package_roots().ok()?;
    let packages = crate::capabilities::load_packages(&roots).ok()?;
    return destination_map_for_root(root, &packages);
}

/// The destination map a loaded external package declares for the game at
/// `root`, when no compiled adapter claims the root. A compiled install is
/// never overridden by an external package map.
pub(crate) fn destination_map_for_root(
    root: &Path,
    packages: &crate::capabilities::package_store::PackageSet,
) -> Option<DestinationMap>
{
    if crate::game::discover_install_at(root).is_some()
    {
        return None;
    }
    for record in packages.records()
    {
        let crate::capabilities::package_store::PackageOutcome::Loaded(package) = &record.outcome
        else
        {
            continue;
        };
        if package.is_compiled_adapter()
        {
            continue;
        }
        let Some(discovery) = &package.discovery else
        {
            continue;
        };
        if !discovery.matches_root(root)
        {
            continue;
        }
        let Some(resolved) = packages.resolved(&record.id) else
        {
            continue;
        };
        if let Some(placement) = &resolved.placement
        {
            return Some(DestinationMap::from_spec(placement));
        }
    }
    return None;
}
