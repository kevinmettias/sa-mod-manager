//! The Nexus game domain an installed game maps to when a mod does not name one.

use super::Path;
use crate::game::GameContext;

/// Nexus game-domain mapping used when a mod does not name one explicitly.
/// The user can override with `update source --nexus-game`; the mapping comes
/// from the loaded package's `game.toml` integration ids.
pub(crate) fn default_nexus_domain(game_root: &Path) -> Option<String>
{
    let context = GameContext::resolve(game_root);
    return context.nexus_domain().map(str::to_string);
}
