//! Which compatibility-catalog rules and loader-policy requirements apply to a game.

use super::{GameInstall, GameAdapterId};

/// Whether a compatibility-catalog rule scoped to `scope` (an adapter id, or
/// none) is about the game `install`. A scoped rule applies to that game
/// alone; an unscoped one belongs to the SA catalog, whose rules encode SA
/// runtime semantics, so another game never matches one by coincidence. An
/// install the manager cannot identify (`None`) resolves no adapter, so no
/// game-specific rule applies to it.
pub(crate) fn is_compat_rule_applicable(install: Option<&GameInstall>, scope: Option<&str>) -> bool
{
    let Some(adapter) = install.map(|install| install.adapter) else
    {
        return false;
    };
    return match scope
    {
        Some(scope) => scope.trim().eq_ignore_ascii_case(adapter.as_str()),
        None => adapter.has_sa_compatibility_catalog_use(),
    };
}

/// Catalog and loader-policy strategies: which adapter's semantic rules apply
/// to a profile, and whether a game's mod folder needs an external patcher.
impl GameAdapterId
{
    /// The compatibility catalog encodes GTA SA runtime semantics (ModLoader,
    /// CLEO, IMG); another adapter must not match SA rules by coincidence.
    pub(crate) fn has_sa_compatibility_catalog_use(self) -> bool
    {
        return matches!(self, GameAdapterId::GtaSa);
    }

    /// Saints Row 2 only loads `Mods/` content through the Juiced patch; the
    /// other adapters load their mod folders natively.
    pub(crate) fn has_patcher_requirement(self) -> bool
    {
        return matches!(self, GameAdapterId::SaintsRow2);
    }
}
