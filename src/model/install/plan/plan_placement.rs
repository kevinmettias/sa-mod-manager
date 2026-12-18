//! Placement resolved once for a plan operation: the compiled adapter, an
//! external package's destination map, or the historical GTA SA fallback.

use crate::prelude::*;
use crate::game::{DestinationMap, platform_destination_map_for_root};

pub(crate) struct PlanPlacement
{
    game_root: PathBuf,
    adapter: Option<GameAdapterId>,
    external: Option<DestinationMap>,
}

impl PlanPlacement
{
    /// Resolve placement for `game_root` once: a compiled adapter match, else
    /// an external package's destination map, else the historical SA fallback.
    pub(crate) fn resolve(game_root: &Path) -> Self
    {
        if let Some(install) = discover_install_at(game_root)
        {
            // A package's placement data for a compiled adapter owns routing
            // when it is loaded; the compiled strategy remains the fallback.
            let mapped = crate::game::destination_map_for_adapter(install.adapter);
            return Self {
                game_root: game_root.to_path_buf(),
                adapter: Some(install.adapter),
                external: mapped,
            };
        }
        if let Some(map) = platform_destination_map_for_root(game_root)
        {
            return Self {
                game_root: game_root.to_path_buf(),
                adapter: None,
                external: Some(map),
            };
        }
        return Self {
            game_root: game_root.to_path_buf(),
            adapter: Some(GameAdapterId::GtaSa),
            external: None,
        };
    }

    pub(crate) fn game_root(&self) -> &Path
    {
        return &self.game_root;
    }

    pub(crate) fn adapter(&self) -> Option<GameAdapterId>
    {
        return self.adapter;
    }

    pub(crate) fn target_root(&self, kind: &TargetKind, package_id: &str) -> PathBuf
    {
        if let Some(map) = &self.external
        {
            return map.target_root(kind, &self.game_root, package_id);
        }
        return self
            .adapter
            .unwrap_or(GameAdapterId::GtaSa)
            .target_root(kind, &self.game_root, package_id);
    }

    pub(crate) fn overlay_target(&self, source: &str) -> Option<PathBuf>
    {
        if let Some(map) = &self.external
        {
            return map.overlay_target(&self.game_root, source);
        }
        if let Some(adapter) = self.adapter
        {
            return adapter.overlay_target(&self.game_root, source);
        }
        return None;
    }

    pub(crate) fn unknown_folder_target(
        &self,
        source: &str,
        shape: SourceShape,
    ) -> Option<PathBuf>
    {
        if let Some(map) = &self.external
        {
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
        if let Some(adapter) = self.adapter
        {
            return adapter.unknown_folder_target(&self.game_root, source, shape);
        }
        return None;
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
