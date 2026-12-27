//! Which compatibility-catalog rules apply to a game.

use crate::game::GameContext;

/// Whether a catalog rule scoped to `scope` (a game id, or none) is about the
/// resolved game. A scoped rule applies to that game alone. A rule a package
/// brings is always scoped, so one without a scope is the person's own and
/// applies to every game. A folder no package claims has no game for a rule to
/// be about.
pub(crate) fn is_compat_rule_applicable(context: &GameContext, scope: Option<&str>) -> bool
{
    let Some(identity) = context.game_identity() else
    {
        return false;
    };
    return scope.is_none_or(|scope| return scope.trim().eq_ignore_ascii_case(&identity));
}
