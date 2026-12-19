//! Maps a manager game root to the Vortex game bucket that holds its downloads.

use super::Path;
use crate::game::GameContext;

/// The Vortex game bucket that corresponds to a manager game root. Vortex uses
/// short ids (`gta4`, `gta5`, `skyrimse`, ...); unknown buckets can still be
/// selected explicitly with `--vortex-game`. The mapping comes from the loaded
/// package's `game.toml` integration ids.
pub(crate) fn vortex_game_for_root(game_root: &Path) -> Option<String>
{
    let context = GameContext::resolve(game_root);
    return context.vortex_game().map(str::to_string);
}

pub(crate) fn is_vortex_game_match(download_game: &str, wanted: &str) -> bool
{
    return download_game.eq_ignore_ascii_case(wanted)
        || (wanted.eq_ignore_ascii_case("gtasa")
            && download_game.eq_ignore_ascii_case("grandtheftautosanandreas"));
}
