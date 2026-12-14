//! Per-game rules for classifying package files: overlay targets, tool-step and manual-payload extensions, saves and user data, loose folders, asset families and layout vocabulary.

use super::{GameAdapterId, normalize_path};

impl GameAdapterId
{
    /// Whether a readme target is a game asset folder this adapter overlays
    /// through its loader. GTA SA is a ModLoader game: `models/`, `data/`,
    /// `anim/` and friends belong in the virtual `modloader/` tree, never a
    /// copy over the vanilla game files. Loose-placement adapters copy into
    /// the game tree directly, so they return false.
    pub(crate) fn is_modloader_overlay_target(self, target: &str) -> bool
    {
        if !matches!(self, GameAdapterId::GtaSa)
        {
            return false;
        }
        let normalized = normalize_path(target).to_ascii_lowercase();
        let first = normalized.split('/').next().unwrap_or("");
        return matches!(first, "models" | "data" | "text" | "anim" | "audio");
    }

    /// Whether an extension is an installer *package*: the file describes
    /// archive edits a tool must apply, so a readme naming it is a manual
    /// package step, never a loose copy of the folder that holds it.
    pub(crate) fn is_installer_package_extension(self, extension: &str) -> bool
    {
        if !matches!(
            self,
            GameAdapterId::GtaSa | GameAdapterId::GtaIv | GameAdapterId::GtaV
        )
        {
            return false;
        }
        return extension.eq_ignore_ascii_case("oiv");
    }

    /// Whether an extension is a step for an external tool wherever the file
    /// sits: an installer package or a binary patch. Even inside a folder the
    /// game loads loose files from, such a file is applied by its tool, never
    /// copied.
    pub(crate) fn is_tool_step_extension(self, extension: &str) -> bool
    {
        return self.is_installer_package_extension(extension)
            || extension.eq_ignore_ascii_case("vcdiff")
            || extension.eq_ignore_ascii_case("xdelta");
    }

    /// The install folder this game reads loose replacement files *and whole
    /// archives* from, if it has one. GTA IV's `update/` overlay (Fusion Fix's
    /// overloader, which ships its own `.img` archives under
    /// `update/GTAIV.EFLC.FusionFix/`) loads them as they are, so a file under
    /// it is a copy into that folder, not an archive edit for OpenIV. GTA V's
    /// `update/` holds `update.rpf` and loads no loose files; its loose folder
    /// is Lenny's Mod Loader's `lml/`, which reads each mod's `install.xml`
    /// and replacement files (`stream/*.yft`, `*.ytd`) from `lml/<mod>/`.
    pub(crate) fn loose_overlay_folder(self) -> Option<&'static str>
    {
        return match self
        {
            GameAdapterId::GtaIv => Some("update"),
            GameAdapterId::GtaV => Some("lml"),
            GameAdapterId::GtaSa
            | GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered => None,
        };
    }

    /// Which uncovered file extensions this adapter cannot install by copying,
    /// and the external tool that applies them. `None` means the manager may
    /// copy the file (or has no opinion), so it is not a manual payload.
    pub(crate) fn manual_payload_rule(
        self,
        extension: &str,
    ) -> Option<(&'static str, &'static str)>
    {
        let openiv = (
            "OpenIV",
            "game archive content must be inserted with OpenIV; the manager does not edit archives",
        );
        let patcher = (
            "xdelta3-compatible patcher",
            "binary patch must be applied by the game's patcher, not copied",
        );
        let is_openiv_package = (
            "OpenIV",
            "OpenIV package (.oiv); apply it in OpenIV, not as loose files",
        );
        return match self
        {
            GameAdapterId::GtaSa => match extension
            {
                "img" | "rpf" => Some(openiv),
                "oiv" => Some(is_openiv_package),
                "vcdiff" | "xdelta" => Some(patcher),
                _ => None,
            },
            GameAdapterId::GtaIv | GameAdapterId::GtaV => match extension
            {
                "img" | "rpf" | "wtd" | "wad" | "dff" | "txd" | "dat" | "wdr" | "wft" | "wbn"
                | "ydr" | "yft" | "ydd" | "ymap" => Some(openiv),
                "oiv" => Some(is_openiv_package),
                "vcdiff" | "xdelta" => Some(patcher),
                _ => None,
            },
            GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered => match extension
            {
                "vcdiff" | "xdelta" => Some(patcher),
                _ => None,
            },
        };
    }

    /// Whether a file name is a game save. Saves belong in the user's save
    /// folder, never in the game root, so a package carrying them is not mod
    /// content to copy.
    pub(crate) fn is_save_file_name(self, name: &str) -> bool
    {
        let lower = name.to_ascii_lowercase();
        return match self
        {
            GameAdapterId::GtaSa => lower.starts_with("gtasasf") && lower.ends_with(".b"),
            GameAdapterId::GtaIv => lower.starts_with("sgta4"),
            GameAdapterId::GtaV => lower.starts_with("sgta5"),
            GameAdapterId::SaintsRow2 => lower.ends_with(".bbsave"),
            GameAdapterId::SaintsRow3 | GameAdapterId::SaintsRow3Remastered =>
            {
                lower.ends_with(".sr3s_pc")
            }
        };
    }

    /// Whether a file name belongs to the player's profile/user-data folder
    /// (settings, caches written beside saves). Only treated as user data when
    /// the package also carries a save, so an ordinary mod shipping one config
    /// is not reclassified.
    pub(crate) fn is_user_data_file_name(self, name: &str) -> bool
    {
        if self.is_save_file_name(name)
        {
            return true;
        }
        return match self
        {
            GameAdapterId::GtaSa => {
                let lower = name.to_ascii_lowercase();
                lower.ends_with(".set")
                    || matches!(
                        lower.as_str(),
                        "cinfo.bin" | "adjustable.cfg" | "stream.ini"
                    )
                    || lower.starts_with("fastman92limitadjuster")
            }
            GameAdapterId::GtaIv
            | GameAdapterId::GtaV
            | GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered => false,
        };
    }

    /// Folder names that select a game variant or episode rather than a
    /// separate payload. A package shipping `IV/` and `EFLC/` trees needs both
    /// trees installed for that install; they are not interchangeable
    /// alternatives, so package-structure heuristics must leave them alone.
    pub(crate) fn variant_folder_tokens(self) -> &'static [&'static str]
    {
        return match self
        {
            GameAdapterId::GtaIv => &["iv", "eflc", "tbogt", "tlad"],
            GameAdapterId::GtaV => &["legacy", "enhanced"],
            GameAdapterId::GtaSa
            | GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered => &[],
        };
    }

    /// Extensions the game loads as loose overrides from its install folder.
    /// Evidence is legacy Saints Row 3 alone: its mods ship `.xtbl`/`.str2_pc`/
    /// `.asm_pc` and their readmes say to copy them into the install folder.
    /// Saints Row 2 mods live in `Mods/<mod>/` (adopted as identity roots), and
    /// Remastered shipped no loose-override evidence, so neither declares any
    /// here until real-install testing says otherwise.
    pub(crate) fn loose_content_extensions(self) -> &'static [&'static str]
    {
        return match self
        {
            GameAdapterId::SaintsRow3 => &["xtbl", "str2_pc", "asm_pc", "crc"],
            GameAdapterId::GtaSa
            | GameAdapterId::GtaIv
            | GameAdapterId::GtaV
            | GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3Remastered => &[],
        };
    }

    /// Folders of the install the game reads loose files from, whatever their
    /// extension: GTA IV keeps its HUD, font and loading-screen textures as
    /// loose `.wtd` files in `pc/textures/`, so a package mirroring that path
    /// replaces them by copying, with no archive to edit.
    pub(crate) fn loose_game_folders(self) -> &'static [&'static str]
    {
        return match self
        {
            GameAdapterId::GtaIv => &["pc/textures"],
            GameAdapterId::GtaSa
            | GameAdapterId::GtaV
            | GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered => &[],
        };
    }

    /// Which asset family a file extension belongs to, for asset-level
    /// composition (`compose --take-family`) and asset tooling. Evidence-scoped:
    /// only extensions the stress run saw as texture/model payloads on that
    /// game's adapters; other adapters declare none until real data says
    /// otherwise.
    pub(crate) fn asset_family(self, extension: &str) -> Option<&'static str>
    {
        let extension = extension.to_ascii_lowercase();
        return match self
        {
            GameAdapterId::GtaSa => match extension.as_str()
            {
                "txd" => Some("texture"),
                "dff" => Some("model"),
                _ => None,
            },
            GameAdapterId::GtaIv | GameAdapterId::GtaV => match extension.as_str()
            {
                "wtd" | "ytd" => Some("texture"),
                "wdd" | "wdr" | "ydr" | "yft" => Some("model"),
                _ => None,
            },
            GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered => None,
        };
    }
}

/// Package-layout vocabulary strategy: GTA IV and GTA V installs use their own
/// tree names (`common/`, `update/`, `x64/`, ...), so a top-level `Data/` folder
/// in their packages is tool data, not the game tree; nested segments still
/// count for every adapter. GTA SA and Saints Row packages use the SA-style
/// vocabulary from the root.
impl GameAdapterId
{
    pub(crate) fn is_game_directories_below_root_only(self) -> bool
    {
        return matches!(self, GameAdapterId::GtaIv | GameAdapterId::GtaV);
    }
}
