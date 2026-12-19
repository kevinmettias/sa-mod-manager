//! Adoption strategies for a live install: its collector style, the runtime files an adopted profile keeps and runtime-patch folders.

#[cfg(test)]
use super::GameAdapterId;

/// How a live install is adopted in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AdoptStyle
{
    /// Loose game-folder trees adopted as identity roots.
    Loose(&'static [&'static str]),
    /// Saints Row's `Mods/` folders plus the runtime patch's own core content.
    SaintsRow,
    /// GTA SA's ModLoader folders, CLEO scripts and root-level changes.
    ModLoader,
}

/// Adoption strategies: which collector a live install uses, which runtime
/// files an adopted profile must keep visible, whether adopted folders are
/// identity roots, and which `Mods/` folders belong to a runtime patch.
impl GameAdapterId
{
    pub(crate) fn adopt_style(self) -> AdoptStyle
    {
        return match self
        {
            GameAdapterId::GtaIv => AdoptStyle::Loose(&["plugins", "scripts"]),
            GameAdapterId::GtaV => AdoptStyle::Loose(&["mods", "scripts", "lml", "plugins"]),
            GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered =>
            {
                AdoptStyle::SaintsRow
            }
            GameAdapterId::GtaSa => AdoptStyle::ModLoader,
        };
    }

    pub(crate) fn adopt_bootstrap_items(self) -> &'static [(&'static str, &'static str)]
    {
        return match self
        {
            GameAdapterId::GtaIv => &[
                ("GTAIV.exe", "GTAIV.exe"),
                ("PlayGTAIV.exe", "PlayGTAIV.exe"),
                ("ASI loader", "dinput8.dll"),
                ("FusionFix", "plugins/GTAIV.EFLC.FusionFix.asi"),
                ("DXVK d3d9", "d3d9.dll"),
                ("DXVK vulkan", "vulkan.dll"),
                ("TLAD", "TLAD"),
                ("TBoGT", "TBoGT"),
            ],
            GameAdapterId::GtaV => &[
                ("GTA5.exe", "GTA5.exe"),
                ("GTA5_Enhanced.exe", "GTA5_Enhanced.exe"),
                ("PlayGTAV.exe", "PlayGTAV.exe"),
                ("ASI loader", "dinput8.dll"),
                ("ASI loader (version.dll)", "version.dll"),
                ("ScriptHookV", "ScriptHookV.dll"),
                ("ScriptHookVDotNet", "ScriptHookVDotNet.asi"),
            ],
            GameAdapterId::SaintsRow2 => &[
                ("SR2_pc.exe", "SR2_pc.exe"),
                ("Patched exe backup", "SR2_pc.exe.bak"),
                ("Juiced patch", "Juiced"),
                ("Juiced launcher", "JuicedSteamXDel.bat"),
            ],
            GameAdapterId::SaintsRow3 => &[
                ("SaintsRowTheThird.exe", "SaintsRowTheThird.exe"),
                ("packfiles/pc", "packfiles/pc"),
            ],
            GameAdapterId::SaintsRow3Remastered => &[
                ("SRTTR.exe", "SRTTR.exe"),
                ("steam_api64.dll", "steam_api64.dll"),
            ],
            GameAdapterId::GtaSa => &[],
        };
    }

    /// Adopted folders keep pointing at the live folder with a direct-managed
    /// root wherever adoption lists game-relative folders (GTA IV/V's loose
    /// trees, every Saints Row's `Mods/<name>`); only SA's ModLoader folders
    /// are modelled as ModLoader-shaped packages. A ModLoader shape on a game
    /// without ModLoader would copy the live folder into `modloader/`.
    pub(crate) fn has_adopt_identity_roots(self) -> bool
    {
        return !matches!(self.adopt_style(), AdoptStyle::ModLoader);
    }

    /// Whether a `Mods/` folder name is the runtime patch's own core content
    /// rather than a user mod (SR2's Juiced patch ships `JUICED - ...` folders).
    pub(crate) fn is_runtime_patch_folder(self, name: &str) -> bool
    {
        if !matches!(self, GameAdapterId::SaintsRow2)
        {
            return false;
        }
        let lower = name.to_ascii_lowercase();
        return lower == "juiced"
            || lower.starts_with("juiced - ")
            || lower.starts_with("juiced-");
    }
}
