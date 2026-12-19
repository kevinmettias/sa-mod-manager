//! Loader readme phrases: how a package's readme names an adapter's loader, rules it out, or names an install without it.

#[cfg(test)]
use crate::game::GameAdapterId;

#[cfg(test)]
impl GameAdapterId
{
    /// Phrases with which a package's own readme rules out this adapter's
    /// loader layout. GTA SA readmes sometimes say "not compatible with
    /// ModLoader installation": the mirror heuristic must then route the
    /// payload into the game tree instead of inventing a loader root the author
    /// rejects. GTA IV/V and Saints Row ship no bundled loader to opt out of.
    pub(crate) fn placement_veto_phrases(self) -> &'static [&'static str]
    {
        return match self
        {
            GameAdapterId::GtaSa => &SA_MODLOADER_VETO_PHRASES,
            GameAdapterId::GtaIv
            | GameAdapterId::GtaV
            | GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered => &[],
        };
    }

    /// Phrases naming an install without this adapter's loader. Alone they rule
    /// the loader layout out like [`Self::placement_veto_phrases`]; beside
    /// another mention of the loader (copy the `With ModLoader` folder into
    /// modloader, or use the files in `Without ModLoader`) they name an
    /// alternative method, and the loader layout stands.
    pub(crate) fn loader_free_phrases(self) -> &'static [&'static str]
    {
        return match self
        {
            GameAdapterId::GtaSa => &SA_MODLOADER_FREE_PHRASES,
            GameAdapterId::GtaIv
            | GameAdapterId::GtaV
            | GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered => &[],
        };
    }

    /// How a readme names this adapter's loader, lowercased.
    pub(crate) fn loader_readme_names(self) -> &'static [&'static str]
    {
        return match self
        {
            GameAdapterId::GtaSa => &SA_MODLOADER_NAMES,
            GameAdapterId::GtaIv
            | GameAdapterId::GtaV
            | GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered => &[],
        };
    }
}

/// How San Andreas readmes rule `ModLoader` out: English, then the readme
/// language packs (Portuguese, Spanish, Russian, Polish). Matched against the
/// readme lowercased in full, so a Cyrillic phrase matches its capitals too.
#[cfg(test)]
pub(super) const SA_MODLOADER_VETO_PHRASES: [&str; 22] = [
    "not compatible with modloader",
    "not compatible with mod loader",
    "not compatible with mod-loader",
    "do not use modloader",
    "don't use modloader",
    "não é compatível com o modloader",
    "não é compatível com modloader",
    "incompatível com o modloader",
    "não use o modloader",
    "não use modloader",
    "nao use modloader",
    "no es compatible con modloader",
    "no es compatible con el modloader",
    "incompatible con modloader",
    "no uses modloader",
    "no use modloader",
    "no usar modloader",
    "не совместим с modloader",
    "несовместим с modloader",
    "не используйте modloader",
    "nie jest kompatybilny z modloaderem",
    "nie używaj modloadera",
];

/// How San Andreas readmes name the method without `ModLoader`, in English and
/// the readme language packs.
#[cfg(test)]
pub(super) const SA_MODLOADER_FREE_PHRASES: [&str; 11] = [
    "without modloader",
    "without mod loader",
    "sem modloader",
    "sem mod loader",
    "sin modloader",
    "sin mod loader",
    "bez modloadera",
    "bez modloader",
    "без modloader",
    "без mod loader",
    "без модлоадер",
];

/// How San Andreas readmes name `ModLoader`, lowercased.
#[cfg(test)]
pub(super) const SA_MODLOADER_NAMES: [&str; 4] = ["modloader", "mod loader", "mod-loader", "модлоадер"];
