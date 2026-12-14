use crate::prelude::*;

/// Path-part counts used to find a folder two or three levels up.
const TWO_PARTS: usize = 2;
const THREE_PARTS: usize = 3;

/// The game family an install belongs to. The adapter id is data; the actual
/// strategy implementations are selected by id so components can be swapped
/// without changing this enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum GameAdapterId
{
    GtaSa,
    GtaIv,
    GtaV,
    SaintsRow2,
    SaintsRow3,
    SaintsRow3Remastered,
}

/// Every adapter, for reading a recorded key back.
const ALL_ADAPTERS: [GameAdapterId; 6] = [
    GameAdapterId::GtaSa,
    GameAdapterId::GtaIv,
    GameAdapterId::GtaV,
    GameAdapterId::SaintsRow2,
    GameAdapterId::SaintsRow3,
    GameAdapterId::SaintsRow3Remastered,
];

impl GameAdapterId
{
    pub(crate) fn as_str(self) -> &'static str
    {
        return match self
        {
            GameAdapterId::GtaSa => "gta-sa",
            GameAdapterId::GtaIv => "gta-iv",
            GameAdapterId::GtaV => "gta-v",
            GameAdapterId::SaintsRow2 => "saints-row-2",
            GameAdapterId::SaintsRow3 => "saints-row-3",
            GameAdapterId::SaintsRow3Remastered => "saints-row-3-remastered",
        };
    }

    /// The adapter a recorded `as_str` key names.
    pub(crate) fn from_key(key: &str) -> Option<Self>
    {
        return ALL_ADAPTERS.into_iter().find(|adapter| adapter.as_str() == key);
    }

    pub(crate) fn display_name(self) -> &'static str
    {
        return match self
        {
            GameAdapterId::GtaSa => "GTA San Andreas",
            GameAdapterId::GtaIv => "GTA IV / EFLC",
            GameAdapterId::GtaV => "GTA V",
            GameAdapterId::SaintsRow2 => "Saints Row 2",
            GameAdapterId::SaintsRow3 => "Saints Row: The Third",
            GameAdapterId::SaintsRow3Remastered => "Saints Row: The Third Remastered",
        };
    }

    /// Whether the game ships an official online component the manager must
    /// keep a single-player profile away from. Vanilla San Andreas is
    /// single-player only; the other in-scope games have official online modes.
    pub(crate) fn has_online_services(self) -> bool
    {
        return !matches!(self, GameAdapterId::GtaSa);
    }

    /// Launch arguments the game's own documentation verifies as offline mode.
    /// An empty list means "not verified": a single-player managed launch is
    /// refused instead of guessing. GTA V's `-scofflineonly` is documented by
    /// Rockstar support ("Launching Grand Theft Auto V on PC in offline mode",
    /// and the full command-line parameter list); the other games have no
    /// verified offline switch.
    pub(crate) fn verified_offline_launch_arguments(self) -> &'static [&'static str]
    {
        return match self
        {
            GameAdapterId::GtaV => &["-scofflineonly"],
            _ => &[],
        };
    }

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

/// Strategy ids selected for a variant. Ids are intentionally strings at this
/// boundary: the registry resolves them to implementations, and profiles can
/// override individual fields without recompiling.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct StrategySelection
{
    pub(crate) placement: String,
    pub(crate) deployment: String,
    pub(crate) load_order: String,
    pub(crate) conflict: String,
    pub(crate) launch: String,
    pub(crate) saves: String,
    pub(crate) bootstrap: String,
}

impl StrategySelection
{
    fn sa() -> Self
    {
        return Self {
            placement: "modloader".to_string(),
            deployment: "copy".to_string(),
            load_order: "modloader-priority".to_string(),
            conflict: "modloader-virtual".to_string(),
            launch: "exe".to_string(),
            saves: "gta-sa".to_string(),
            bootstrap: "gta-sa".to_string(),
        };
    }

    fn gta_iv() -> Self
    {
        return Self {
            placement: "gta-iv-loose".to_string(),
            deployment: "copy".to_string(),
            load_order: "asi-alpha".to_string(),
            conflict: "path".to_string(),
            launch: "exe".to_string(),
            saves: "gta-iv".to_string(),
            bootstrap: "gta-iv".to_string(),
        };
    }

    fn saints_row() -> Self
    {
        return Self {
            placement: "saints-row-loose".to_string(),
            deployment: "copy".to_string(),
            load_order: "none".to_string(),
            conflict: "path".to_string(),
            launch: "exe".to_string(),
            saves: "saints-row".to_string(),
            bootstrap: "saints-row".to_string(),
        };
    }

    fn gta_v() -> Self
    {
        return Self {
            placement: "gta-v-loose".to_string(),
            deployment: "copy".to_string(),
            load_order: "asi-alpha".to_string(),
            conflict: "path".to_string(),
            launch: "exe".to_string(),
            saves: "gta-v".to_string(),
            bootstrap: "gta-v".to_string(),
        };
    }
}

/// One launchable configuration inside an install (IV vs EFLC vs a specific
/// game build). Profiles are scoped to a variant.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct GameVariant
{
    pub(crate) id: String,
    pub(crate) display_name: String,
    pub(crate) executables: Vec<String>,
    pub(crate) episodes: Vec<String>,
    pub(crate) strategies: StrategySelection,
    pub(crate) evidence: Vec<String>,
}

/// A discovered game installation. One install may expose several variants
/// (for example GTA IV CE and its EFLC episode data).
#[derive(Clone, Debug, Serialize)]
pub(crate) struct GameInstall
{
    pub(crate) id: String,
    pub(crate) adapter: GameAdapterId,
    pub(crate) display_name: String,
    pub(crate) root: String,
    pub(crate) variants: Vec<GameVariant>,
    pub(crate) evidence: Vec<String>,
}

/// Inspect one directory as a game root (or a Steam wrapper containing a nested
/// game root). Returns `None` when no supported executable is present.
pub(crate) fn discover_install_at(root: &Path) -> Option<GameInstall>
{
    if !root.is_dir()
    {
        return None;
    }
    if let Some(install) = discover_gta_sa(root)
    {
        return Some(install);
    }
    if let Some(install) = discover_gta_iv(root)
    {
        return Some(install);
    }
    if let Some(install) = discover_gta_v(root)
    {
        return Some(install);
    }
    if let Some(install) = discover_saints_row(root)
    {
        return Some(install);
    }
    return None;
}

fn discover_gta_sa(root: &Path) -> Option<GameInstall>
{
    let exe = ["gta_sa.exe", "gta-sa.exe"]
        .into_iter()
        .find(|name| root.join(name).is_file())?;
    return Some(GameInstall {
        id: install_id(GameAdapterId::GtaSa, root),
        adapter: GameAdapterId::GtaSa,
        display_name: GameAdapterId::GtaSa.display_name().to_string(),
        root: root.display().to_string(),
        variants: vec![GameVariant {
            id: "sa-1.0".to_string(),
            display_name: "GTA SA 1.0".to_string(),
            executables: vec![exe.to_string()],
            episodes: Vec::new(),
            strategies: StrategySelection::sa(),
            evidence: vec![format!("executable: {exe}")],
        }],
        evidence: vec![format!("executable: {exe}")],
    });
}
