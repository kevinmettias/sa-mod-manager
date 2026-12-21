//! Placement strategy helpers: package-declared destination maps for target kinds and overlay trees.

use crate::prelude::TargetKind;
use std::path::{Path, PathBuf};

#[cfg(feature = "game-strategies")]
pub(crate) use sa_mod_manager_game_strategies::PlacementStrategy;

#[cfg(not(feature = "game-strategies"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// strategy-selection-type: PlacementStrategy
pub(crate) enum PlacementStrategy
{
    DestinationMap,
}

#[cfg(not(feature = "game-strategies"))]
impl PlacementStrategy
{
    pub(crate) const ALL: [PlacementStrategy; 1] = [PlacementStrategy::DestinationMap];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            PlacementStrategy::DestinationMap => "destination-map",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|strategy| strategy.id() == id);
    }
}

/// Execute a resolved placement strategy against the package policy it names.
pub(crate) fn resolve_placement(
    strategy: PlacementStrategy,
    spec: &crate::capabilities::package_store::PlacementSpec,
) -> DestinationMap
{
    return match strategy
    {
        PlacementStrategy::DestinationMap => DestinationMap::from_spec(spec),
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
    readme_archive_targets: Vec<String>,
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
            readme_archive_targets: spec.readme_archive_targets.clone(),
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

    /// Package-declared readme target keys that name image/archive folders.
    pub(crate) fn readme_archive_targets(&self) -> &[String]
    {
        return &self.readme_archive_targets;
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

    /// Whether the package placement map declares this destination key.
    pub(crate) fn has_destination(&self, key: &str) -> bool
    {
        let Ok(id) = crate::prelude::DestinationId::parse(key) else
        {
            return false;
        };
        return self.destinations.contains_key(&id);
    }

    pub(crate) fn target_root(&self, kind: &TargetKind, game_root: &Path, package_id: &str) -> PathBuf
    {
        let key = kind.to_string();
        return self
            .destination_target_root(&key, game_root, package_id)
            .unwrap_or_else(|| game_root.to_path_buf());
    }

    /// The package-relative destination template for a target kind, with
    /// `{package}` and `{modloader_package}` resolved for `package_id`.
    pub(crate) fn destination_template(&self, kind: &TargetKind, package_id: &str) -> Option<String>
    {
        let destination = self
            .destinations
            .get(&crate::prelude::DestinationId::parse(kind.key()).ok()?)?;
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
        return Some(if trimmed.is_empty() || trimmed == "." {
            ".".to_string()
        } else {
            trimmed.to_string()
        });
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
