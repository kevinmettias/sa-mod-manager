use crate::prelude::*;

#[cfg(test)]
mod online_services;
#[cfg(test)]
mod package_content;
mod install;
mod discovery;
mod catalog_policy;
mod content_guidance;
#[cfg(test)]
mod runtime_logs;
#[cfg(test)]
mod bootstrap_checks;
#[cfg(test)]
mod adoption;
mod unknown_folder_placement;
mod foreign_content;
mod resolution;

pub(crate) use self::install::{GameInstall, GameVariant, StrategySelection};
pub(crate) use self::discovery::{discover_install_at, discover_installs, install_root_for};
pub(crate) use self::resolution::{
    ExternalInstall, ExternalVariant, GameContext, GameResolution, shared_readme_runtime_steps,
    discover_external_installs,
    external_bootstrap_spec_for_root, external_component_rules_for_root,
    external_diagnostics_spec_for_root, external_install_for_root,
    external_save_spec_for_root, game_root_is_recognized, game_root_is_recognized_with_packages, ensure_unambiguous_root,
    resolve_game_at, resolve_game_id,
};
#[cfg(test)]
pub(crate) use self::resolution::{
    adapter_uses_sa_compatibility_catalog, adopt_spec_for_adapter, compatibility_spec_for_adapter,
    saves_spec_for_adapter, strategy_ids_for_adapter,
};
pub(crate) use self::catalog_policy::is_compat_rule_applicable;
#[cfg(test)]
pub(crate) use self::bootstrap_checks::BootstrapKind;
#[cfg(test)]
pub(crate) use self::adoption::AdoptStyle;
pub(crate) use self::unknown_folder_placement::SourceShape;
pub(crate) use self::foreign_content::refuse_content_for_another_game;

/// The game family an install belongs to. The adapter id is data; the actual
/// strategy implementations are selected by id so components can be swapped
/// without changing this enum.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum GameAdapterId
{
    GtaSa,
    GtaIv,
    GtaV,
    SaintsRow2,
    SaintsRow3,
    SaintsRow3Remastered,
}

#[cfg(test)]
impl GameAdapterId
{
    pub(crate) fn as_str(self) -> &'static str
    {
        return match self
        {
            GameAdapterId::GtaSa => "gta-sa",
            GameAdapterId::GtaIv => "gta-iv",
            GameAdapterId::GtaV => "gta-v",
            GameAdapterId::SaintsRow2 => "saints-row-2",
            GameAdapterId::SaintsRow3 => "saints-row-3",
            GameAdapterId::SaintsRow3Remastered => "saints-row-3-remastered",
        };
    }

    /// The adapter a recorded `as_str` key names.
    pub(crate) fn from_key(key: &str) -> Option<Self>
    {
        return match key
        {
            "gta-sa" => Some(GameAdapterId::GtaSa),
            "gta-iv" => Some(GameAdapterId::GtaIv),
            "gta-v" => Some(GameAdapterId::GtaV),
            "saints-row-2" => Some(GameAdapterId::SaintsRow2),
            "saints-row-3" => Some(GameAdapterId::SaintsRow3),
            "saints-row-3-remastered" => Some(GameAdapterId::SaintsRow3Remastered),
            _ => None,
        };
    }

    pub(crate) fn display_name(self) -> &'static str
    {
        return match self
        {
            GameAdapterId::GtaSa => "GTA San Andreas",
            GameAdapterId::GtaIv => "GTA IV / EFLC",
            GameAdapterId::GtaV => "GTA V",
            GameAdapterId::SaintsRow2 => "Saints Row 2",
            GameAdapterId::SaintsRow3 => "Saints Row: The Third",
            GameAdapterId::SaintsRow3Remastered => "Saints Row: The Third Remastered",
        };
    }
}

/// Whether the host has a compiled implementation for this open game id.
pub(crate) fn is_compiled_adapter_game(game: &GameId) -> bool
{
    return matches!(
        game.as_str(),
        "gta-sa"
            | "gta-iv"
            | "gta-v"
            | "saints-row-2"
            | "saints-row-3"
            | "saints-row-3-remastered"
    );
}

/// The compiled adapter a package's declared game id names, when the host has
/// one. Tests use the typed registry; production package loading asks
/// `is_compiled_adapter_game`.
#[cfg(test)]
pub(crate) fn adapter_for_game_id(game: &GameId) -> Option<GameAdapterId>
{
    return GameAdapterId::from_key(game.as_str());
}

pub(crate) use crate::game_strategies::{ConflictStrategy, DeploymentStrategy, DestinationMap, LaunchStrategy, LoadOrderStrategy, SaveScanKind, SaveSnapshotKind};
#[cfg(test)]
pub(crate) use crate::game_strategies::SavesStrategy;
#[cfg(test)]
pub(crate) use crate::game_strategies::PlacementStrategy;
#[cfg(test)]
pub(crate) use crate::game_strategies::platform_destination_map_for_root;

#[cfg(test)]
mod tests;
