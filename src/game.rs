use crate::prelude::*;

mod install;
mod discovery;
mod catalog_policy;
mod content_guidance;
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
pub(crate) use self::catalog_policy::is_compat_rule_applicable;
pub(crate) use self::unknown_folder_placement::SourceShape;
pub(crate) use self::foreign_content::refuse_content_for_another_game;

/// Test-only parity fixture for bundled package ids and display names.
/// Production resolves open `GameId` values and reads every policy from loaded
/// packages; no production module may reference this type.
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

    pub(crate) fn game_id(self) -> GameId
    {
        return GameId::parse(self.as_str()).expect("compiled adapter game id is valid");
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

pub(crate) use crate::game_strategies::{ConflictStrategy, DeploymentStrategy, DestinationMap, LaunchStrategy, LoadOrderStrategy};

#[cfg(test)]
mod tests;
