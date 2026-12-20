//! Placement resolved once for a plan operation: the loaded package's
//! destination map, with the game root as the destination when none declares
//! placement.

use crate::prelude::*;
use crate::game::DestinationMap;

pub(crate) struct PlanPlacement
{
    game_root: PathBuf,
    external: Option<DestinationMap>,
    compatibility: Option<crate::capabilities::package_store::CompatibilitySpec>,
    modloader_runtime: bool,
}

impl PlanPlacement
{
    /// Resolve placement for `game_root` once from the loaded package's
    /// placement data.
    pub(crate) fn resolve(game_root: &Path) -> Self
    {
        let context = crate::game::GameContext::resolve(game_root);
        let external = context
            .placement_spec()
            .map(DestinationMap::from_spec);
        let compatibility = context.compatibility().cloned();
        return Self {
            game_root: game_root.to_path_buf(),
            external,
            compatibility,
            modloader_runtime: context.has_modloader_runtime(),
        };
    }

    /// Whether a readme target is a game asset folder this game overlays
    /// through its loader, using package content rules when present.
    pub(crate) fn is_modloader_overlay_target(&self, target: &str) -> bool
    {
        let Some(spec) = &self.compatibility else
        {
            return false;
        };
        let normalized = normalize_path(target).to_ascii_lowercase();
        let first = normalized.split('/').next().unwrap_or("");
        return spec
            .content
            .modloader_overlay_folders
            .iter()
            .any(|folder| folder == first);
    }

    /// Whether the resolved game uses ModLoader runtime mechanics, from its
    /// loaded package metadata.
    pub(crate) fn has_modloader_runtime(&self) -> bool
    {
        return self.modloader_runtime;
    }

    pub(crate) fn game_root(&self) -> &Path
    {
        return &self.game_root;
    }

    /// Game-folder names the loaded package declares for readme placement.
    pub(crate) fn game_directories(&self) -> &[String]
    {
        return self
            .external
            .as_ref()
            .map(|map| map.game_directories())
            .unwrap_or(&[]);
    }

    /// Asset folder names readme lines may mention.
    pub(crate) fn readme_asset_folders(&self) -> &[String]
    {
        return self
            .external
            .as_ref()
            .map(|map| map.readme_asset_folders())
            .unwrap_or(&[]);
    }

    pub(crate) fn readme_target(&self, key: &str) -> Option<&str>
    {
        return self.external.as_ref()?.readme_target(key);
    }

    pub(crate) fn readme_archive_targets(&self) -> &[String]
    {
        return self
            .external
            .as_ref()
            .map(|map| map.readme_archive_targets())
            .unwrap_or(&[]);
    }

    /// Whether the loaded package's placement map declares this destination key.
    pub(crate) fn has_destination(&self, key: &str) -> bool
    {
        return self
            .external
            .as_ref()
            .is_some_and(|map| map.has_destination(key));
    }

    pub(crate) fn target_root(&self, kind: &TargetKind, package_id: &str) -> PathBuf
    {
        if let Some(map) = &self.external
        {
            return map.target_root(kind, &self.game_root, package_id);
        }
        return self.game_root.to_path_buf();
    }

    pub(crate) fn overlay_target(&self, source: &str) -> Option<PathBuf>
    {
        return self.external.as_ref()?.overlay_target(&self.game_root, source);
    }

    pub(crate) fn unknown_folder_target(
        &self,
        source: &str,
        shape: SourceShape,
    ) -> Option<PathBuf>
    {
        let map = self.external.as_ref()?;
        if !map.keeps_unknown_folders()
        {
            return None;
        }
        let source = normalize_path(source);
        if matches!(shape, SourceShape::File) || source.is_empty() || source == "."
        {
            return None;
        }
        return Some(self.game_root.join(&source));
    }

    /// A package component's own destination, when an external package maps
    /// its component id.
    pub(crate) fn component_target_root(
        &self,
        component_id: &str,
        package_id: &str,
    ) -> Option<PathBuf>
    {
        let map = self.external.as_ref()?;
        return map.destination_target_root(component_id, &self.game_root, package_id);
    }
}
