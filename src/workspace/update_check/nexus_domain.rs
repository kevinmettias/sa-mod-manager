//! The Nexus game domain an installed game maps to when a mod does not name one.

use super::{Path, discover_install_at, GameAdapterId};

/// Nexus game-domain mapping used when a mod does not name one explicitly.
/// The user can override with `update source --nexus-game`.
pub(crate) fn default_nexus_domain(game_root: &Path) -> Option<&'static str>
{
    let install = discover_install_at(game_root)?;
    return Some(match install.adapter
    {
        GameAdapterId::GtaSa => "gtasanandreas",
        GameAdapterId::GtaIv => "gta4",
        GameAdapterId::GtaV => "gta5",
        GameAdapterId::SaintsRow2 => "saintsrow2",
        GameAdapterId::SaintsRow3 => "saintsrowthethird",
        GameAdapterId::SaintsRow3Remastered => "saintsrowthethirdremastered",
    });
}
