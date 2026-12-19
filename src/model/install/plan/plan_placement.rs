//! Placement resolved once for a plan operation: the compiled adapter, an
//! external package's destination map, or the historical GTA SA fallback.

use crate::prelude::*;
use crate::game::DestinationMap;

pub(crate) struct PlanPlacement
{
    game_root: PathBuf,
    adapter: Option<GameAdapterId>,
    external: Option<DestinationMap>,
    compatibility: Option<crate::capabilities::package_store::CompatibilitySpec>,
    modloader_runtime: bool,
}

impl PlanPlacement
{
    /// Resolve placement for `game_root` once: a compiled adapter match, else
    /// an external package's destination map, else the historical SA fallback.
    pub(crate) fn resolve(game_root: &Path) -> Self
    {
        let context = crate::game::GameContext::resolve(game_root);
        let adapter = context.adapter();
        // A package's placement data for a compiled adapter or external game
        // owns routing when loaded; the compiled strategy remains the fallback.
        let external = context
            .placement_spec()
            .map(DestinationMap::from_spec);
        let compatibility = context.compatibility().cloned();
        if adapter.is_some() || external.is_some()
        {
            let modloader_runtime = context.has_modloader_runtime(adapter);
            return Self {
                game_root: game_root.to_path_buf(),
                adapter,
                external,
                compatibility,
                modloader_runtime,
            };
        }
        return Self {
            game_root: game_root.to_path_buf(),
            adapter: Some(GameAdapterId::GtaSa),
            external: None,
            compatibility,
            modloader_runtime: context.has_modloader_runtime(Some(GameAdapterId::GtaSa)),
        };
    }

    /// Whether a readme target is a game asset folder this game overlays
    /// through its loader, using package content rules when present.
    pub(crate) fn is_modloader_overlay_target(&self, target: &str) -> bool
    {
        if let Some(spec) = &self.compatibility
        {
            let normalized = normalize_path(target).to_ascii_lowercase();
            let first = normalized.split('/').next().unwrap_or("");
            return spec
                .content
                .modloader_overlay_folders
                .iter()
                .any(|folder| folder == first);
        }
        return self
            .adapter
            .is_some_and(|adapter| adapter.is_modloader_overlay_target(target));
    }

    /// Whether the resolved game uses ModLoader runtime mechanics, from its
    /// loaded package metadata or the compiled adapter fallback.
    pub(crate) fn has_modloader_runtime(&self) -> bool
    {
        return self.modloader_runtime;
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
