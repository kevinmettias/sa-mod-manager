//! Which compatibility-catalog rules and loader-policy requirements apply to a game.

use crate::game::GameContext;
/// Whether a compatibility-catalog rule scoped to `scope` (a game id, or
/// none) is about the resolved game. A scoped rule applies to that game alone;
/// an unscoped one belongs to the SA catalog, whose rules encode SA runtime
/// semantics, so another game never matches one by coincidence. A root with no
/// resolved package matches no game-specific rule.
pub(crate) fn is_compat_rule_applicable(context: &GameContext, scope: Option<&str>) -> bool
{
    let Some(identity) = context.game_identity() else
    {
        return false;
    };
    return match scope
    {
        Some(scope) => scope.trim().eq_ignore_ascii_case(&identity),
        None => context.has_modloader_runtime(),
    };
}
