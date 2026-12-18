//! Maps a manager game root to the Vortex game bucket that holds its downloads.

use super::{Path, GameAdapterId};
use crate::game::GameContext;

/// The Vortex game bucket that corresponds to a manager game root. Vortex uses
/// short ids (`gta4`, `gta5`, `skyrimse`, ...); unknown buckets can still be
/// selected explicitly with `--vortex-game`. A loaded package's `game.toml`
/// integration wins; the compiled adapter mapping is the fallback.
pub(crate) fn vortex_game_for_root(game_root: &Path) -> Option<String>
{
    let context = GameContext::resolve(game_root);
    if let Some(game) = context.vortex_game()
    {
        return Some(game.to_string());
    }
    let install = context.install.as_ref()?;
    return Some(match install.adapter
    {
        GameAdapterId::GtaSa => "gtasa",
        GameAdapterId::GtaIv => "gta4",
        GameAdapterId::GtaV => "gta5",
        GameAdapterId::SaintsRow2 => "saintsrow2",
        GameAdapterId::SaintsRow3 => "saintsrowthethird",
        GameAdapterId::SaintsRow3Remastered => "saintsrowthethirdremastered",
    }
    .to_string());
}

pub(crate) fn is_vortex_game_match(download_game: &str, wanted: &str) -> bool
{
    return download_game.eq_ignore_ascii_case(wanted)
        || (wanted.eq_ignore_ascii_case("gtasa")
            && download_game.eq_ignore_ascii_case("grandtheftautosanandreas"));
}
