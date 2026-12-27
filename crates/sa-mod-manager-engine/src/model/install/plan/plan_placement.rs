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
    folder_loader: bool,
    runtime_providers: Vec<String>,
    runtime_requirements: BTreeMap<DestinationId, String>,
    loader_destination: Option<DestinationId>,
    apply_order: Vec<DestinationId>,
}

impl PlanPlacement
{
    /// Resolve placement for `game_root` once from the loaded package's
    /// placement data.
    pub fn resolve(game_root: &Path) -> Self
    {
        let context = crate::game::GameContext::resolve(game_root);
        let external = context.placement_map();
        let compatibility = context.compatibility().cloned();
        let runtime_providers = context
            .placement_spec()
            .map(|spec| spec.runtime_providers.clone())
            .unwrap_or_default();
        let runtime_requirements = context
            .placement_spec()
            .map(|spec| spec.runtime_requirements.clone())
            .unwrap_or_default();
        let loader_destination = context
            .placement_spec()
            .and_then(|spec| spec.loader_destination.clone());
        let apply_order = context
            .placement_spec()
            .map(|spec| spec.apply_order.clone())
            .unwrap_or_default();
        return Self {
            game_root: game_root.to_path_buf(),
            external,
            compatibility,
            folder_loader: context.has_folder_loader(),
            runtime_providers,
            runtime_requirements,
            loader_destination,
            apply_order,
        };
    }

    /// Whether a readme target is a game asset folder this game overlays
    /// through its loader, using package content rules when present.
    pub(crate) fn is_loader_overlay_target(&self, target: &str) -> bool
    {
        let Some(spec) = &self.compatibility else
        {
            return false;
        };
        let normalized = normalize_path(target).to_ascii_lowercase();
        let first = normalized.split('/').next().unwrap_or("");
        return spec
            .content
            .loader_overlay_folders
            .iter()
            .any(|folder| folder == first);
    }

    /// Whether a folder at the top of a mod is one of the game's own by its name.
    pub(crate) fn is_top_game_directory(&self, folder: &str) -> bool
    {
        let below_root_only = self
            .compatibility
            .as_ref()
            .is_some_and(|spec| return spec.content.game_directories_below_root_only);
        return !below_root_only
            && self
                .game_directories()
                .iter()
                .any(|known| return known.eq_ignore_ascii_case(folder));
    }

    /// Whether the resolved game's package declares a loader that reads each
    /// mod from a folder of its own.
    pub(crate) fn has_folder_loader(&self) -> bool
    {
        return self.folder_loader;
    }

    pub fn game_root(&self) -> &Path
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

    pub(crate) fn readme_target(&self, key: &str) -> Option<&str>
    {
        return self.external.as_ref()?.readme_target(key);
    }

    pub(crate) fn canonical_readme_target_key(&self, target: &str) -> String
    {
        let normalized = normalize_path(target).to_ascii_lowercase();
        if normalized == "."
        {
            return TargetKind::DIRECT_MANAGED.key().to_string();
        }
        return self
            .external
            .as_ref()
            .map(|map| return map.canonical_destination_key(&normalized))
            .unwrap_or(normalized);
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

    /// The destination kind of the package's loader tree, when declared.
    pub(crate) fn loader_destination_kind(&self) -> Option<TargetKind>
    {
        return self.loader_destination.clone().map(TargetKind::custom);
    }

    /// Whether `kind` is the package's declared loader destination.
    pub(crate) fn is_loader_destination(&self, kind: &TargetKind) -> bool
    {
        return self
            .loader_destination
            .as_ref()
            .is_some_and(|destination| destination.as_str() == kind.key());
    }

    /// The package-declared apply rank for a destination kind. Bootstrap
    /// still applies first; undeclared kinds sort after declared ones.
    pub(crate) fn target_order(&self, kind: &TargetKind) -> usize
    {
        let kind = &self.current_kind(kind.clone());
        if let Some(index) = self
            .apply_order
            .iter()
            .position(|destination| destination.as_str() == kind.key())
        {
            return index;
        }
        if kind == &TargetKind::BOOTSTRAP
        {
            return 0;
        }
        return self.apply_order.len().saturating_add(1);
    }

    /// The package-relative target template for a kind, used when a plan root
    /// lies outside the game root.
    pub(crate) fn destination_template(&self, kind: &TargetKind, package_id: &str) -> String
    {
        if let Some(map) = &self.external
            && let Some(template) = map.destination_template(kind, package_id)
        {
            return template;
        }
        return ".".to_string();
    }

    /// Whether this destination kind is gated by a runtime requirement the
    /// package declares (regardless of whether it is currently provided).
    pub(crate) fn requires_runtime(&self, kind: &TargetKind) -> bool
    {
        return DestinationId::parse(kind.key())
            .ok()
            .is_some_and(|id| self.runtime_requirements.contains_key(&id));
    }

    /// Resolve a destination kind against the package's runtime policy: a
    /// destination that requires a runtime this package does not provide falls
    /// back to the direct-managed destination, so a package never claims a
    /// runtime the game does not have.
    pub(crate) fn resolve_target_kind(&self, kind: TargetKind) -> TargetKind
    {
        let kind = self.current_kind(kind);
        let Some(destination) = DestinationId::parse(kind.key()).ok() else
        {
            return kind;
        };
        let Some(required) = self.runtime_requirements.get(&destination) else
        {
            return kind;
        };
        if self.runtime_providers.iter().any(|provider| provider == required)
        {
            return kind;
        }
        return TargetKind::DIRECT_MANAGED;
    }

    /// `kind` under the name the package has for that destination now. One it does not know stays
    /// as the record says it.
    fn current_kind(&self, kind: TargetKind) -> TargetKind
    {
        let current = self.external.as_ref().and_then(|map| return map.destination_of_kind(&kind));
        return current.map_or(kind, TargetKind::custom);
    }

    /// The destination of this game for content of the kind `route` names. What the game's package
    /// says nothing about keeps the route's name, and goes to the game folder as every destination
    /// does that the package has no folder for.
    pub(crate) fn kind_of_route(&self, route: &DestinationId) -> TargetKind
    {
        return self
            .external
            .as_ref()
            .and_then(|map| return map.destination_of_route(route))
            .map_or_else(|| return TargetKind::custom(route.clone()), TargetKind::custom);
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
