//! Package-content strategy: loader layouts and delivery shapes an adapter understands.

#[cfg(test)]
use crate::game::GameAdapterId;

/// Package-content strategies: which path prefixes a game treats as a
/// loadable tree, which delivery shapes its runtime understands, and whether
/// the GTA SA runtime mechanics (ModLoader, CLEO, catalog) apply at all.
#[cfg(test)]
impl GameAdapterId
{
    /// GTA IV/V load .NET scripts from `scripts/`; SA keeps them beside the
    /// executable and Saints Row keeps mods under `Mods/`.
    pub(crate) fn has_scripts_folder(self) -> bool
    {
        return matches!(self, GameAdapterId::GtaIv | GameAdapterId::GtaV);
    }

    /// Saints Row loads each `Mods/<folder>` as one mod (SR2 through Juiced).
    pub(crate) fn is_mods_folder_mod_root(self) -> bool
    {
        return matches!(
            self,
            GameAdapterId::SaintsRow2
                | GameAdapterId::SaintsRow3
                | GameAdapterId::SaintsRow3Remastered
        );
    }

    /// GTA V vehicles can ship as add-on DLC packs; replacement-only packages
    /// get the conversion hint.
    pub(crate) fn has_add_on_delivery_support(self) -> bool
    {
        return matches!(self, GameAdapterId::GtaV);
    }

    /// ModLoader profiles, per-folder priorities, CLEO/ASI root layout and the
    /// compatibility catalog are GTA SA runtime mechanics; other adapters used
    /// their own loaders.
    pub(crate) fn has_sa_runtime_mechanics(self) -> bool
    {
        return matches!(self, GameAdapterId::GtaSa);
    }

    /// Whether the game's executable is 64-bit. A plugin shipped as `x86` and
    /// `x64` builds runs only in the build matching it.
    pub(crate) fn is_64_bit_game(self) -> bool
    {
        return matches!(self, GameAdapterId::GtaV | GameAdapterId::SaintsRow3Remastered);
    }
}
