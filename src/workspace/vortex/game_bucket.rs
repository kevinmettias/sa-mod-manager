//! Maps a manager game root to the Vortex game bucket that holds its downloads.

use super::{Path, discover_install_at, GameAdapterId};

/// The Vortex game bucket that corresponds to a manager game root. Vortex uses
/// short ids (`gta4`, `gta5`, `skyrimse`, ...); unknown buckets can still be
/// selected explicitly with `--vortex-game`.
pub(crate) fn vortex_game_for_root(game_root: &Path) -> Option<&'static str>
{
    let install = discover_install_at(game_root)?;
    return Some(match install.adapter
    {
        GameAdapterId::GtaSa => "gtasa",
        GameAdapterId::GtaIv => "gta4",
        GameAdapterId::GtaV => "gta5",
        GameAdapterId::SaintsRow2 => "saintsrow2",
        GameAdapterId::SaintsRow3 => "saintsrowthethird",
        GameAdapterId::SaintsRow3Remastered => "saintsrowthethirdremastered",
    });
}

pub(crate) fn is_vortex_game_match(download_game: &str, wanted: &str) -> bool
{
    return download_game.eq_ignore_ascii_case(wanted)
        || (wanted.eq_ignore_ascii_case("gtasa")
            && download_game.eq_ignore_ascii_case("grandtheftautosanandreas"));
}
