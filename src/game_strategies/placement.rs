//! Placement strategy: where each target kind materializes for an adapter, and the placement guidance the game panel shows.

use crate::game::GameAdapterId;
use crate::prelude::TargetKind;
use std::path::{Path, PathBuf};

/// Presentation and scaffold strategies: the placement guidance the game panel
/// shows, and whether OpenIV `.oiv` scaffolding applies (RPF/IMG edits are
/// manual there).
impl GameAdapterId
{
    /// What the manager does with content for this adapter. The strings mirror
    /// `docs/gta-semantics.md`; the strategies themselves are the methods on
    /// this type.
    pub(crate) fn placement_rules(self) -> &'static [&'static str]
    {
        return match self
        {
            GameAdapterId::GtaSa => &[
                "Mod Loader content goes to modloader/<priority>_<mod>.",
                "CLEO scripts and their text/modules live under CLEO/.",
                "Root ASI and proxy DLLs are bootstrap actions and are never auto-applied.",
                "gta3.img edits are written through Mod Loader mirrors.",
            ],
            GameAdapterId::GtaIv => &[
                "ASI/plugins go to plugins/; scripts go to scripts/.",
                "Packages carrying update/, common/, pc/, platform/, TLAD/, TBoGT/, EFLC/ keep that tree.",
                "Proxy DLLs (dinput8, d3d9/vulkan) stay at the game root.",
                "RPF/IMG packages are gated for review; edit them with OpenIV, then import loose results.",
            ],
            GameAdapterId::GtaV => &[
                "ASI plugins and ScriptHookV loaders stay at the game root (ScriptHookV loads .asi there).",
                "ScriptHookVDotNet scripts (.net.dll) go to scripts/.",
                "Packages carrying update/, common/, platform/, x64/, mods/, lml/ keep that tree.",
                "RPF/DLC edits (update.rpf, dlcpacks) are gated for review; build a .oiv scaffold and apply it in OpenIV.",
            ],
            GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered => &[
                "Loose files are copied to the game root with a journal and backup.",
                "Packages carrying Mods/, packfiles/ or cache/ keep that tree (SR2 Juiced mods, SR3 archives, Remastered cache archives).",
                "VPP/xdelta/Juiced archive edits are not automated; a .vpp_pc replacement is gated for review and copied wholesale only after approval.",
            ],
        };
    }

    /// OpenIV `.oiv` scaffolding applies where RPF/IMG edits stay manual.
    pub(crate) fn has_openiv_scaffold_use(self) -> bool
    {
        return matches!(self, GameAdapterId::GtaIv | GameAdapterId::GtaV);
    }
}

/// Placement strategy: where a target kind materializes for one adapter.
/// GTA IV and GTA V route into their own loader layouts, Saints Row installs
/// loose content at the game root, and anything unrecognised keeps the
/// historical GTA SA placement so existing behaviour is unchanged.
impl GameAdapterId
{
    pub(crate) fn target_root(
        self,
        kind: &TargetKind,
        game_root: &Path,
        package_id: &str,
    ) -> PathBuf
    {
        return match self
        {
            GameAdapterId::GtaIv => gta_iv_target_root(kind, game_root),
            GameAdapterId::GtaV => gta_v_target_root(kind, game_root),
            GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered =>
            {
                game_root.to_path_buf()
            }
            GameAdapterId::GtaSa => gta_sa_target_root(kind, game_root, package_id),
        };
    }
}

pub(super) fn gta_sa_target_root(kind: &TargetKind, game_root: &Path, package_id: &str) -> PathBuf
{
    return match kind
    {
        TargetKind::ModLoader => game_root
            .join("modloader")
            .join(crate::settings::modloader_folder_name(package_id)),
        TargetKind::Cleo => game_root.join("CLEO"),
        TargetKind::CleoText => game_root.join("CLEO").join("cleo_text"),
        TargetKind::CleoPlugin => game_root.join("CLEO").join("cleo_plugins"),
        TargetKind::CleoModules => game_root.join("CLEO").join("cleo_modules"),
        TargetKind::CleoSaves => game_root.join("CLEO").join("cleo_saves"),
        TargetKind::Asi => game_root.to_path_buf(),
        // SA's ASI loaders read plugins from `scripts/` as well as beside the
        // executable; a readme that names the scripts folder means that one.
        TargetKind::Scripts => game_root.join("scripts"),
        TargetKind::Bootstrap => game_root.to_path_buf(),
        TargetKind::DirectManaged => game_root.to_path_buf(),
    };
}

/// GTA IV placement: ASI/plug-ins live in `plugins/`, script mods in
/// `scripts/`, and proxy DLLs stay at the game root. There is no Mod Loader
/// equivalent.
pub(super) fn gta_iv_target_root(kind: &TargetKind, game_root: &Path) -> PathBuf
{
    return match kind
    {
        TargetKind::ModLoader | TargetKind::Asi | TargetKind::CleoPlugin | TargetKind::CleoModules =>
        {
            game_root.join("plugins")
        }
        TargetKind::Cleo | TargetKind::CleoText | TargetKind::CleoSaves => game_root.join("scripts"),
        TargetKind::Scripts => game_root.join("scripts"),
        TargetKind::Bootstrap | TargetKind::DirectManaged => game_root.to_path_buf(),
    };
}

/// GTA V placement: ASI/plugins load from the game root (ScriptHookV), .NET
/// scripts load from `scripts/`, and packages that already carry a game tree
/// keep it.
pub(super) fn gta_v_target_root(kind: &TargetKind, game_root: &Path) -> PathBuf
{
    return match kind
    {
        TargetKind::Cleo | TargetKind::CleoText | TargetKind::CleoSaves | TargetKind::Scripts =>
        {
            game_root.join("scripts")
        }
        TargetKind::ModLoader
        | TargetKind::CleoPlugin
        | TargetKind::CleoModules
        | TargetKind::Asi
        | TargetKind::Bootstrap
        | TargetKind::DirectManaged => game_root.to_path_buf(),
    };
}
