//! The Nexus game domain an installed game maps to when a mod does not name one.

use super::{Path, GameAdapterId};
use crate::game::GameContext;

/// Nexus game-domain mapping used when a mod does not name one explicitly.
/// The user can override with `update source --nexus-game`. A loaded package's
/// `game.toml` integration wins; the compiled adapter mapping is the fallback.
pub(crate) fn default_nexus_domain(game_root: &Path) -> Option<String>
{
    let context = GameContext::resolve(game_root);
    if let Some(domain) = context.nexus_domain()
    {
        return Some(domain.to_string());
    }
    let install = context.install.as_ref()?;
    return Some(match install.adapter
    {
        GameAdapterId::GtaSa => "gtasanandreas",
        GameAdapterId::GtaIv => "gta4",
        GameAdapterId::GtaV => "gta5",
        GameAdapterId::SaintsRow2 => "saintsrow2",
        GameAdapterId::SaintsRow3 => "saintsrowthethird",
        GameAdapterId::SaintsRow3Remastered => "saintsrowthethirdremastered",
    }
    .to_string());
}
