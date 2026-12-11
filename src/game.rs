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
    pub(crate) fn modloader_overlay_target(self, target: &str) -> bool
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
        let openiv_package = (
            "OpenIV",
            "OpenIV package (.oiv); apply it in OpenIV, not as loose files",
        );
        return match self
        {
            GameAdapterId::GtaSa => match extension
            {
                "img" | "rpf" => Some(openiv),
                "oiv" => Some(openiv_package),
                "vcdiff" | "xdelta" => Some(patcher),
                _ => None,
            },
            GameAdapterId::GtaIv | GameAdapterId::GtaV => match extension
            {
                "img" | "rpf" | "wtd" | "wad" | "dff" | "txd" | "dat" | "wdr" | "wft" | "wbn"
                | "ydr" | "yft" | "ydd" | "ymap" => Some(openiv),
                "oiv" => Some(openiv_package),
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
        let lower = name.to_ascii_lowercase();
        return match self
        {
            GameAdapterId::GtaSa => {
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

fn discover_gta_iv(root: &Path) -> Option<GameInstall>
{
    // Complete Edition may be installed one level below the Steam wrapper.
    let (game_root, nested) = if root.join("GTAIV.exe").is_file()
    {
        (root.to_path_buf(), false)
    }
    else if root.join("GTAIV").join("GTAIV.exe").is_file()
    {
        (root.join("GTAIV"), true)
    }
    else
    {
        return None;
    };
    let mut variants = Vec::new();
    let mut episodes = Vec::new();
    for (folder, label) in [("TLAD", "The Lost and Damned"), ("TBoGT", "The Ballad of Gay Tony")]
    {
        if game_root.join(folder).is_dir()
        {
            episodes.push(label.to_string());
        }
    }
    let update_marker = fs::read_to_string(game_root.join("update").join("update.txt"))
        .unwrap_or_default();
    let complete_edition = update_marker
        .to_ascii_lowercase()
        .contains("complete edition");
    let variant_id = if complete_edition { "iv-ce" } else { "iv-legacy" };
    let variant_name = if complete_edition
    {
        "GTA IV: Complete Edition"
    }
    else
    {
        "GTA IV (legacy)"
    };
    let mut executables = vec!["GTAIV.exe".to_string()];
    if game_root.join("PlayGTAIV.exe").is_file()
    {
        executables.push("PlayGTAIV.exe".to_string());
    }
    let mut evidence = vec![format!("executable: {}", game_root.join("GTAIV.exe").display())];
    if complete_edition
    {
        evidence.push("update/update.txt: Complete Edition".to_string());
    }
    variants.push(GameVariant {
        id: variant_id.to_string(),
        display_name: variant_name.to_string(),
        executables,
        episodes: episodes.clone(),
        strategies: StrategySelection::gta_iv(),
        evidence,
    });
    if game_root.join("EFLC.exe").is_file()
    {
        variants.push(GameVariant {
            id: "eflc".to_string(),
            display_name: "Episodes from Liberty City".to_string(),
            executables: vec!["EFLC.exe".to_string()],
            episodes: episodes.clone(),
            strategies: StrategySelection::gta_iv(),
            evidence: vec!["executable: EFLC.exe".to_string()],
        });
    }
    let mut evidence = vec![format!(
        "executable: {}",
        game_root.join("GTAIV.exe").display()
    )];
    if nested
    {
        evidence.push(format!("nested game root under {}", root.display()));
    }
    if complete_edition
    {
        evidence.push("update/update.txt: Complete Edition".to_string());
    }
    return Some(GameInstall {
        id: install_id(GameAdapterId::GtaIv, &game_root),
        adapter: GameAdapterId::GtaIv,
        display_name: GameAdapterId::GtaIv.display_name().to_string(),
        root: game_root.display().to_string(),
        variants,
        evidence,
    });
}

fn discover_gta_v(root: &Path) -> Option<GameInstall>
{
    let mut variants = Vec::new();
    let mut evidence = Vec::new();
    let legacy = root.join("GTA5.exe").is_file();
    let enhanced = root.join("GTA5_Enhanced.exe").is_file();
    let launcher = root.join("PlayGTAV.exe").is_file();
    if legacy
    {
        let mut executables = vec!["GTA5.exe".to_string()];
        if launcher
        {
            executables.push("PlayGTAV.exe".to_string());
        }
        variants.push(GameVariant {
            id: "gtav-legacy".to_string(),
            display_name: "GTA V (Legacy)".to_string(),
            executables,
            episodes: Vec::new(),
            strategies: StrategySelection::gta_v(),
            evidence: vec![format!(
                "executable: {}",
                root.join("GTA5.exe").display()
            )],
        });
        evidence.push(format!("executable: {}", root.join("GTA5.exe").display()));
    }
    if enhanced
    {
        let mut executables = vec!["GTA5_Enhanced.exe".to_string()];
        if launcher
        {
            executables.push("PlayGTAV.exe".to_string());
        }
        variants.push(GameVariant {
            id: "gtav-enhanced".to_string(),
            display_name: "GTA V Enhanced".to_string(),
            executables,
            episodes: Vec::new(),
            strategies: StrategySelection::gta_v(),
            evidence: vec![format!(
                "executable: {}",
                root.join("GTA5_Enhanced.exe").display()
            )],
        });
        evidence.push(format!(
            "executable: {}",
            root.join("GTA5_Enhanced.exe").display()
        ));
    }
    if variants.is_empty()
    {
        return None;
    }
    if root.join("update").is_dir()
    {
        evidence.push("update/ overlay present".to_string());
    }
    if launcher
    {
        evidence.push("PlayGTAV.exe launcher present".to_string());
    }
    return Some(GameInstall {
        id: install_id(GameAdapterId::GtaV, root),
        adapter: GameAdapterId::GtaV,
        display_name: GameAdapterId::GtaV.display_name().to_string(),
        root: root.display().to_string(),
        variants,
        evidence,
    });
}

fn discover_saints_row(root: &Path) -> Option<GameInstall>
{
    let (adapter, exe, variant_id) = if root.join("SR2_pc.exe").is_file()
    {
        (GameAdapterId::SaintsRow2, "SR2_pc.exe", "sr2")
    }
    else if root.join("SRTTR.exe").is_file()
    {
        (
            GameAdapterId::SaintsRow3Remastered,
            "SRTTR.exe",
            "sr3-remastered",
        )
    }
    else if root.join("SaintsRowTheThird.exe").is_file()
    {
        (GameAdapterId::SaintsRow3, "SaintsRowTheThird.exe", "sr3")
    }
    else
    {
        return None;
    };
    // Alternate launch targets that ship beside the main executable.
    let mut executables = vec![exe.to_string()];
    let alternates: &[&str] = match adapter
    {
        GameAdapterId::SaintsRow3 => &["SaintsRowTheThird_DX11.exe", "game_launcher.exe"],
        _ => &[],
    };
    for alternate in alternates
    {
        if root.join(alternate).is_file()
        {
            executables.push(alternate.to_string());
        }
    }
    return Some(GameInstall {
        id: install_id(adapter, root),
        adapter,
        display_name: adapter.display_name().to_string(),
        root: root.display().to_string(),
        variants: vec![GameVariant {
            id: variant_id.to_string(),
            display_name: adapter.display_name().to_string(),
            executables,
            episodes: Vec::new(),
            strategies: StrategySelection::saints_row(),
            evidence: vec![format!("executable: {exe}")],
        }],
        evidence: vec![format!("executable: {exe}")],
    });
}

/// The game root of the install at `path`: the folder discovery reports, which
/// differs from `path` when the game sits below a wrapper (GTA IV Complete
/// Edition under Steam's `Grand Theft Auto IV/GTAIV`). A path that is not a
/// supported install is returned unchanged. Every user-supplied game root
/// (`--install`, `--game`, config, environment, detection) goes through this,
/// so placement, state and launch all use the folder the game actually runs
/// from.
pub(crate) fn install_root_for(path: &Path) -> PathBuf
{
    return discover_install_at(path)
        .map(|install| PathBuf::from(install.root))
        .unwrap_or_else(|| path.to_path_buf());
}

/// Whether a compatibility-catalog rule scoped to `scope` (an adapter id, or
/// none) is about the game `install`. A scoped rule applies to that game
/// alone; an unscoped one belongs to the SA catalog, whose rules encode SA
/// runtime semantics, so another game never matches one by coincidence. An
/// install the manager cannot identify (`None`) is treated as San Andreas, the
/// catalog's home.
pub(crate) fn compat_rule_applies(install: Option<&GameInstall>, scope: Option<&str>) -> bool
{
    let adapter = install
        .map(|install| install.adapter)
        .unwrap_or(GameAdapterId::GtaSa);
    return match scope
    {
        Some(scope) => scope.trim().eq_ignore_ascii_case(adapter.as_str()),
        None => adapter.uses_sa_compatibility_catalog(),
    };
}

fn install_id(adapter: GameAdapterId, root: &Path) -> String
{
    return safe_name(&format!("{}-{}", adapter.as_str(), root.display()));
}

/// Discover installs directly under each root and one level below it. This is
/// deliberately bounded: Steam's `common` folder is the intended root, and we
/// never walk an entire drive.
pub(crate) fn discover_installs(roots: &[PathBuf]) -> Vec<GameInstall>
{
    let mut installs = Vec::new();
    for root in roots
    {
        if let Some(install) = discover_install_at(root)
        {
            installs.push(install);
        }
        let Ok(entries) = fs::read_dir(root) else {
            continue;
        };
        for entry in entries.filter_map(|entry| entry.ok())
        {
            if !entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false)
            {
                continue;
            }
            if let Some(install) = discover_install_at(&entry.path())
            {
                installs.push(install);
            }
        }
    }
    installs.sort_by(|left, right| left.id.cmp(&right.id));
    installs.dedup_by(|left, right| left.id == right.id);
    return installs;
}

/// Which catalog/hazard checks apply to a detected install: the SA runtime
/// catalog, GTA IV's content hazards, GTA V's, or the Saints Row ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ContentHazardKind
{
    SaCatalog,
    GtaIv,
    GtaV,
    SaintsRow,
}

/// Adapter-owned content guidance that is not a catalog rule: GTA V add-on DLC
/// packages need registration in `dlclist.xml`, which other adapters have no
/// concept of.
impl GameAdapterId
{
    pub(crate) fn content_hazard_kind(self) -> ContentHazardKind
    {
        return match self
        {
            GameAdapterId::GtaSa => ContentHazardKind::SaCatalog,
            GameAdapterId::GtaIv => ContentHazardKind::GtaIv,
            GameAdapterId::GtaV => ContentHazardKind::GtaV,
            GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered =>
            {
                ContentHazardKind::SaintsRow
            }
        };
    }

    pub(crate) fn add_on_pack_registration_reason(self, path: &str) -> Option<String>
    {
        if !matches!(self, GameAdapterId::GtaV)
        {
            return None;
        }
        return addon_package_reason(path);
    }
}

fn addon_package_reason(path: &str) -> Option<String>
{
    let folder = addon_package_folder(path)?;
    return Some(format!(
        "add-on DLC folder `{folder}`: copy it under mods/update/x64/dlcpacks/ (or insert `{folder}/dlc.rpf` with OpenIV), then add `<item>dlcpacks:/{folder}/</item>` to dlclist.xml with OpenIV"
    ));
}

/// The dlc pack name of an add-on archive: `<name>/dlc.rpf` or
/// `.../dlcpacks/<name>/dlc.rpf`. A generic `Files/dlc.rpf` names no pack, so
/// it gets no registration guidance.
fn addon_package_folder(path: &str) -> Option<String>
{
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let archive = parts.last()?;
    if !archive.eq_ignore_ascii_case("dlc.rpf")
    {
        return None;
    }
    let folder = parts.get(parts.len().checked_sub(TWO_PARTS)?)?;
    let placeholders = ["files", "mods", "update", "x64", "dlcpacks"];
    if placeholders
        .iter()
        .any(|placeholder| folder.eq_ignore_ascii_case(placeholder))
    {
        return None;
    }
    let is_under_dlcpacks = parts
        .len()
        .checked_sub(THREE_PARTS)
        .and_then(|index| parts.get(index))
        .is_some_and(|parent| parent.eq_ignore_ascii_case("dlcpacks"));
    if parts.len() == TWO_PARTS || is_under_dlcpacks
    {
        return Some(folder.to_string());
    }
    return None;
}

/// A runtime log whose tail helps explain a failed run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RuntimeLogFile
{
    pub(crate) path: &'static str,
    pub(crate) lines: usize,
}

/// Runtime-log strategy: the loader/script-hook logs a failed run writes,
/// with how many tail lines the doctor keeps. Saints Row reports the GTA SA
/// runtime logs as its fallback until it has dedicated tails.
impl GameAdapterId
{
    pub(crate) fn runtime_log_files(self) -> &'static [RuntimeLogFile]
    {
        const GTA_IV: [RuntimeLogFile; 3] = [
            RuntimeLogFile {
                path: "ScriptHook.log",
                lines: 30,
            },
            RuntimeLogFile {
                path: "ScriptHookDotNet.log",
                lines: 30,
            },
            RuntimeLogFile {
                path: "asiloader.log",
                lines: 30,
            },
        ];
        const GTA_V: [RuntimeLogFile; 2] = [
            RuntimeLogFile {
                path: "ScriptHookV.log",
                lines: 30,
            },
            RuntimeLogFile {
                path: "ScriptHookVDotNet.log",
                lines: 30,
            },
        ];
        const SA: [RuntimeLogFile; 2] = [
            RuntimeLogFile {
                path: "modloader/modloader.log",
                lines: 30,
            },
            RuntimeLogFile {
                path: "cleo.log",
                lines: 20,
            },
        ];
        return match self
        {
            GameAdapterId::GtaIv => &GTA_IV,
            GameAdapterId::GtaV => &GTA_V,
            _ => &SA,
        };
    }
}

/// Which runtime-layer collector a game's bootstrap verification uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BootstrapKind
{
    GtaIv,
    GtaV,
    SaintsRow,
    GtaSa,
}

/// One runtime-layer entry a bootstrap report checks: a file or folder the
/// game needs to load mods (an executable, a loader DLL, a pack tree).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RuntimeCheckSpec
{
    pub(crate) id: &'static str,
    pub(crate) label: &'static str,
    pub(crate) relative: &'static str,
    pub(crate) required: bool,
    pub(crate) directory: bool,
}

/// Bootstrap strategy: the runtime collector, the executable the report names,
/// the entries it checks and which executables must be large-address-aware.
impl GameAdapterId
{
    pub(crate) fn bootstrap_kind(self) -> BootstrapKind
    {
        return match self
        {
            GameAdapterId::GtaIv => BootstrapKind::GtaIv,
            GameAdapterId::GtaV => BootstrapKind::GtaV,
            GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered =>
            {
                BootstrapKind::SaintsRow
            }
            GameAdapterId::GtaSa => BootstrapKind::GtaSa,
        };
    }

    pub(crate) fn runtime_executable(self) -> Option<&'static str>
    {
        return match self
        {
            GameAdapterId::SaintsRow2 => Some("SR2_pc.exe"),
            GameAdapterId::SaintsRow3 => Some("SaintsRowTheThird.exe"),
            GameAdapterId::SaintsRow3Remastered => Some("SRTTR.exe"),
            _ => None,
        };
    }

    pub(crate) fn runtime_checks(self) -> &'static [RuntimeCheckSpec]
    {
        return match self
        {
            GameAdapterId::SaintsRow2 => &[
                // Juiced is the community patch that loads Mods/<folder> content.
                RuntimeCheckSpec {
                    id: "juiced",
                    label: "Juiced patch",
                    relative: "Juiced",
                    required: false,
                    directory: true,
                },
                RuntimeCheckSpec {
                    id: "mods",
                    label: "Loose mods folder",
                    relative: "Mods",
                    required: false,
                    directory: true,
                },
                RuntimeCheckSpec {
                    id: "d3d9",
                    label: "d3d9.dll (proxy/loader)",
                    relative: "d3d9.dll",
                    required: false,
                    directory: false,
                },
                RuntimeCheckSpec {
                    id: "unpatched-backup",
                    label: "Unpatched executable backup",
                    relative: "sr2_pc_unpatched.exe",
                    required: false,
                    directory: false,
                },
                RuntimeCheckSpec {
                    id: "xdelta",
                    label: "Juiced xdelta patcher",
                    relative: "patches/xdelta3.exe",
                    required: false,
                    directory: false,
                },
            ],
            // Legacy SR3 keeps its packed data under packfiles/pc.
            GameAdapterId::SaintsRow3 => &[RuntimeCheckSpec {
                id: "packfiles",
                label: "packfiles/pc data",
                relative: "packfiles/pc",
                required: true,
                directory: true,
            }],
            // Remastered keeps its packed archives under cache/.
            GameAdapterId::SaintsRow3Remastered => &[
                RuntimeCheckSpec {
                    id: "cache",
                    label: "Remastered cache archives",
                    relative: "cache",
                    required: true,
                    directory: true,
                },
                RuntimeCheckSpec {
                    id: "videos",
                    label: "Game videos",
                    relative: "videos",
                    required: false,
                    directory: true,
                },
                RuntimeCheckSpec {
                    id: "steam-api",
                    label: "steam_api64.dll",
                    relative: "steam_api64.dll",
                    required: false,
                    directory: false,
                },
            ],
            _ => &[],
        };
    }

    /// Executables whose large-address-aware flag the bootstrap report shows;
    /// memory-heavy mods crash without the patch.
    pub(crate) fn large_address_aware_executables(self) -> &'static [&'static str]
    {
        return match self
        {
            GameAdapterId::SaintsRow2 => &["SR2_pc.exe"],
            GameAdapterId::SaintsRow3 => &["SaintsRowTheThird.exe", "SaintsRowTheThird_DX11.exe"],
            _ => &[],
        };
    }

    pub(crate) fn large_address_aware_id(self, exe: &str) -> String
    {
        return match self
        {
            GameAdapterId::SaintsRow2 => "laa".to_string(),
            _ => format!(
                "laa-{}",
                exe.trim_end_matches(".exe").to_ascii_lowercase()
            ),
        };
    }

    pub(crate) fn large_address_aware_label(self, exe: &str) -> String
    {
        return match self
        {
            GameAdapterId::SaintsRow2 => "4GB / large-address-aware patch".to_string(),
            _ => format!("{exe} 4GB / LAA patch"),
        };
    }

    pub(crate) fn large_address_aware_missing_detail(self) -> &'static str
    {
        return match self
        {
            GameAdapterId::SaintsRow2 =>
            {
                "not large-address-aware (apply the 4GB patch via Juiced)"
            }
            _ => "not large-address-aware",
        };
    }
}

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
    pub(crate) fn adopt_uses_identity_roots(self) -> bool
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

/// Catalog and loader-policy strategies: which adapter's semantic rules apply
/// to a profile, and whether a game's mod folder needs an external patcher.
impl GameAdapterId
{
    /// The compatibility catalog encodes GTA SA runtime semantics (ModLoader,
    /// CLEO, IMG); another adapter must not match SA rules by coincidence.
    pub(crate) fn uses_sa_compatibility_catalog(self) -> bool
    {
        return matches!(self, GameAdapterId::GtaSa);
    }

    /// Saints Row 2 only loads `Mods/` content through the Juiced patch; the
    /// other adapters load their mod folders natively.
    pub(crate) fn mod_folder_requires_patcher(self) -> bool
    {
        return matches!(self, GameAdapterId::SaintsRow2);
    }
}

/// Whether a payload source names one file or a folder.
#[derive(Clone, Copy)]
pub(crate) enum SourceShape
{
    File,
    Folder,
}

impl SourceShape
{
    fn is_file(self) -> bool
    {
        return matches!(self, SourceShape::File);
    }
}

/// Unknown top-level payload folders: GTA IV and GTA V have no ModLoader, so a
/// folder the manager does not recognise keeps its own name under the game root
/// (`menyooStuff/` for Menyoo) instead of being flattened. SA and Saints Row
/// route their payloads, so an unknown folder has no automatic target.
impl GameAdapterId
{
    pub(crate) fn unknown_folder_target(
        self,
        game_root: &Path,
        source: &str,
        source_shape: SourceShape,
    ) -> Option<PathBuf>
    {
        let source_is_file = source_shape.is_file();
        let keeps_unknown_folders = matches!(self, GameAdapterId::GtaIv | GameAdapterId::GtaV);
        if !keeps_unknown_folders
        {
            return None;
        }
        let source = normalize_path(source);
        if source_is_file || source.is_empty() || source == "."
        {
            return None;
        }
        return Some(game_root.join(&source));
    }
}

/// Package-layout vocabulary strategy: GTA IV and GTA V installs use their own
/// tree names (`common/`, `update/`, `x64/`, ...), so a top-level `Data/` folder
/// in their packages is tool data, not the game tree; nested segments still
/// count for every adapter. GTA SA and Saints Row packages use the SA-style
/// vocabulary from the root.
impl GameAdapterId
{
    pub(crate) fn game_directories_only_below_root(self) -> bool
    {
        return matches!(self, GameAdapterId::GtaIv | GameAdapterId::GtaV);
    }
}

pub(crate) use crate::game_strategies::{SaveScanKind, SaveSnapshotKind};

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the adapter tables under judgment are what these name.
    const IV_LOG_COUNT: usize = 3;
    const IV_LINE_LIMIT: usize = 30;
    const V_LOG_COUNT: usize = 2;
    const SA_LINE_LIMIT: usize = 20;
    const SR2_CHECK_COUNT: usize = 5;
    const THIRD_CHECK_INDEX: usize = 2;
    const LAA_EXECUTABLE_COUNT: usize = 2;
    const DOCUMENT_FOLDER_COUNT: usize = 2;

    fn temp_root(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-game-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("the test fixture is created before this assertion reads it");
        return root;
    }

    #[test]
    fn asset_families_are_evidence_scoped_per_adapter()
    {
        assert_eq!(GameAdapterId::GtaSa.asset_family("TXD"), Some("texture"));
        assert_eq!(GameAdapterId::GtaSa.asset_family("dff"), Some("model"));
        assert_eq!(GameAdapterId::GtaIv.asset_family("wtd"), Some("texture"));
        assert_eq!(GameAdapterId::GtaIv.asset_family("wdr"), Some("model"));
        assert_eq!(GameAdapterId::GtaV.asset_family("ytd"), Some("texture"));
        assert_eq!(GameAdapterId::GtaV.asset_family("ydr"), Some("model"));
        assert_eq!(GameAdapterId::GtaSa.asset_family("ini"), None);
        assert_eq!(GameAdapterId::SaintsRow2.asset_family("txd"), None);
        assert_eq!(GameAdapterId::SaintsRow3.asset_family("xtbl"), None);
    }

    #[test]
    fn save_and_user_data_file_names_are_adapter_specific()
    {
        assert!(GameAdapterId::GtaSa.is_user_data_file_name("GTASAsf2.b"));
        assert!(GameAdapterId::GtaSa.is_user_data_file_name("gta_sa.set"));
        assert!(GameAdapterId::GtaSa.is_user_data_file_name("CINFO.BIN"));
        assert!(GameAdapterId::GtaSa.is_user_data_file_name("stream.ini"));
        assert!(!GameAdapterId::GtaSa.is_user_data_file_name("data/handling.cfg"));
        assert!(GameAdapterId::SaintsRow3.is_user_data_file_name("sr3save_02.sr3s_pc"));
        // Only GTA SA has the extra profile files today.
        assert!(!GameAdapterId::GtaV.is_user_data_file_name("cinfo.bin"));
    }

    #[test]
    fn saints_row3_lists_alternate_launchers()
    {
        let root = temp_root("sr3-exes");
        fs::write(root.join("SaintsRowTheThird.exe"), b"exe").expect("write fixture");
        fs::write(root.join("SaintsRowTheThird_DX11.exe"), b"exe").expect("write fixture");
        fs::write(root.join("game_launcher.exe"), b"exe").expect("write fixture");
        let install = discover_install_at(&root).expect("SR3 is detected");
        assert_eq!(install.adapter, GameAdapterId::SaintsRow3);
        let executables = &install.variants[0].executables;
        assert!(executables.contains(&"SaintsRowTheThird.exe".to_string()));
        assert!(executables.contains(&"SaintsRowTheThird_DX11.exe".to_string()));
        assert!(executables.contains(&"game_launcher.exe".to_string()));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn detects_gta_v_legacy_and_enhanced_variants()
    {
        let root = temp_root("gta-v");
        fs::write(root.join("GTA5.exe"), b"exe").expect("write fixture");
        fs::write(root.join("PlayGTAV.exe"), b"exe").expect("write fixture");
        let install = discover_install_at(&root).expect("GTA V is detected");
        assert_eq!(install.adapter, GameAdapterId::GtaV);
        let legacy = install
            .variants
            .iter()
            .find(|variant| variant.id == "gtav-legacy")
            .expect("legacy variant");
        assert!(legacy.executables.contains(&"GTA5.exe".to_string()));
        assert!(legacy.executables.contains(&"PlayGTAV.exe".to_string()));

        fs::write(root.join("GTA5_Enhanced.exe"), b"exe").expect("write fixture");
        let install = discover_install_at(&root).expect("GTA V Enhanced is detected");
        assert!(install
            .variants
            .iter()
            .any(|variant| variant.id == "gtav-enhanced"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn detects_sa_iv_ce_and_saints_row_fixtures()
    {
        let root = temp_root("detect");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let sa = discover_install_at(&root).expect("SA is detected");
        assert_eq!(sa.adapter, GameAdapterId::GtaSa);
        assert_eq!(sa.variants[0].id, "sa-1.0");

        let iv_root = root.join("Grand Theft Auto IV");
        fs::create_dir_all(iv_root.join("GTAIV").join("update")).expect("create fixture");
        fs::create_dir_all(iv_root.join("GTAIV").join("TLAD")).expect("create fixture");
        fs::write(iv_root.join("GTAIV").join("GTAIV.exe"), b"exe").expect("write fixture");
        fs::write(iv_root.join("GTAIV").join("PlayGTAIV.exe"), b"exe").expect("write fixture");
        fs::write(
            iv_root.join("GTAIV").join("update").join("update.txt"),
            "Grand Theft Auto IV: The Complete Edition with Fusion Fix",
        )
        .expect("write fixture");
        let iv = discover_install_at(&iv_root).expect("GTA IV is detected");
        assert_eq!(iv.adapter, GameAdapterId::GtaIv);
        assert_eq!(iv.variants[0].id, "iv-ce");
        assert_eq!(iv.variants[0].episodes, vec!["The Lost and Damned".to_string()]);

        let sr_root = temp_root("sr2");
        fs::write(sr_root.join("SR2_pc.exe"), b"exe").expect("write fixture");
        let sr = discover_install_at(&sr_root).expect("SR2 is detected");
        assert_eq!(sr.adapter, GameAdapterId::SaintsRow2);

        fs::remove_dir_all(&root).expect("remove fixture");
        fs::remove_dir_all(&sr_root).expect("remove fixture");
    }

    #[test]
    fn target_placement_is_an_adapter_strategy()
    {
        let root = PathBuf::from("game");
        assert_eq!(
            GameAdapterId::GtaIv.target_root(&TargetKind::Asi, &root, "pkg"),
            root.join("plugins")
        );
        assert_eq!(
            GameAdapterId::GtaIv.target_root(&TargetKind::Scripts, &root, "pkg"),
            root.join("scripts")
        );
        assert_eq!(
            GameAdapterId::GtaV.target_root(&TargetKind::Asi, &root, "pkg"),
            root
        );
        assert_eq!(
            GameAdapterId::GtaV.target_root(&TargetKind::Scripts, &root, "pkg"),
            root.join("scripts")
        );
        assert_eq!(
            GameAdapterId::SaintsRow3.target_root(&TargetKind::Asi, &root, "pkg"),
            root
        );
        assert_eq!(
            GameAdapterId::GtaSa.target_root(&TargetKind::Asi, &root, "pkg"),
            root
        );
        assert_eq!(
            GameAdapterId::GtaSa.target_root(&TargetKind::CleoPlugin, &root, "pkg"),
            root.join("CLEO").join("cleo_plugins")
        );
    }

    #[test]
    fn overlay_recognition_is_an_adapter_strategy()
    {
        let root = PathBuf::from("game");
        assert_eq!(
            GameAdapterId::GtaV.overlay_target(&root, "update/update.rpf"),
            Some(root.join("update").join("update.rpf"))
        );
        assert_eq!(
            GameAdapterId::SaintsRow3.overlay_target(&root, "Mods/MyMod/x.xtbl"),
            Some(root.join("Mods").join("MyMod").join("x.xtbl"))
        );
        assert_eq!(
            GameAdapterId::SaintsRow3.overlay_target(&root, "optional_mod_stuff/x.xtbl"),
            None
        );
        assert_eq!(
            GameAdapterId::GtaSa.overlay_target(&root, "update/update.rpf"),
            None
        );
    }

    #[test]
    fn package_content_rules_are_adapter_strategies()
    {
        assert!(GameAdapterId::GtaIv.has_scripts_folder());
        assert!(GameAdapterId::GtaV.has_scripts_folder());
        assert!(!GameAdapterId::GtaSa.has_scripts_folder());
        assert!(GameAdapterId::SaintsRow3.mods_folder_is_mod_root());
        assert!(!GameAdapterId::GtaV.mods_folder_is_mod_root());
        assert!(GameAdapterId::GtaV.supports_add_on_delivery());
        assert!(!GameAdapterId::GtaIv.supports_add_on_delivery());
        assert!(GameAdapterId::GtaSa.has_sa_runtime_mechanics());
        assert!(!GameAdapterId::SaintsRow2.has_sa_runtime_mechanics());
    }

    #[test]
    fn every_adapter_answers_the_policy_surface()
    {
        for adapter in [
            GameAdapterId::GtaSa,
            GameAdapterId::GtaIv,
            GameAdapterId::GtaV,
            GameAdapterId::SaintsRow2,
            GameAdapterId::SaintsRow3,
            GameAdapterId::SaintsRow3Remastered,
        ]
        {
            assert!(!adapter.as_str().is_empty());
            assert!(!adapter.display_name().is_empty());
            assert!(
                !adapter.placement_rules().is_empty(),
                "{} has no placement guidance",
                adapter.as_str()
            );
            let locations = adapter.save_locations();
            assert!(
                !locations.documents_folders.is_empty()
                    || locations.steam_app_id.is_some()
                    || locations.local_app_data_folder.is_some(),
                "{} declares no save location",
                adapter.as_str()
            );
            let _ = adapter.save_snapshot_kind();
            let _ = adapter.save_scan_kind();
            let _ = adapter.bootstrap_kind();
            let _ = adapter.runtime_log_files();
            let _ = adapter.variant_folder_tokens();
        }
    }

    #[test]
    fn runtime_logs_are_an_adapter_strategy()
    {
        let iv = GameAdapterId::GtaIv.runtime_log_files();
        assert_eq!(iv.len(), IV_LOG_COUNT);
        assert_eq!(iv[0].path, "ScriptHook.log");
        assert_eq!(iv[0].lines, IV_LINE_LIMIT);
        let v = GameAdapterId::GtaV.runtime_log_files();
        assert_eq!(v.len(), V_LOG_COUNT);
        assert_eq!(v[0].path, "ScriptHookV.log");
        let sa = GameAdapterId::GtaSa.runtime_log_files();
        assert_eq!(sa[0].path, "modloader/modloader.log");
        assert_eq!(sa[1].path, "cleo.log");
        assert_eq!(sa[1].lines, SA_LINE_LIMIT);
        assert_eq!(GameAdapterId::SaintsRow2.runtime_log_files(), sa);
    }

    #[test]
    fn bootstrap_is_an_adapter_strategy()
    {
        assert_eq!(GameAdapterId::GtaIv.bootstrap_kind(), BootstrapKind::GtaIv);
        assert_eq!(GameAdapterId::GtaV.bootstrap_kind(), BootstrapKind::GtaV);
        assert_eq!(
            GameAdapterId::SaintsRow2.bootstrap_kind(),
            BootstrapKind::SaintsRow
        );
        assert_eq!(GameAdapterId::GtaSa.bootstrap_kind(), BootstrapKind::GtaSa);
        assert_eq!(
            GameAdapterId::SaintsRow2.runtime_executable(),
            Some("SR2_pc.exe")
        );
        assert_eq!(GameAdapterId::GtaV.runtime_executable(), None);
        let sr2 = GameAdapterId::SaintsRow2.runtime_checks();
        assert_eq!(sr2.len(), SR2_CHECK_COUNT);
        assert_eq!(sr2[0].id, "juiced");
        assert!(sr2[0].directory);
        assert!(!sr2[THIRD_CHECK_INDEX].directory);
        assert!(GameAdapterId::SaintsRow3.runtime_checks()[0].required);
        assert_eq!(
            GameAdapterId::SaintsRow3.large_address_aware_executables().len(),
            LAA_EXECUTABLE_COUNT
        );
        assert_eq!(
            GameAdapterId::SaintsRow2.large_address_aware_id("SR2_pc.exe"),
            "laa"
        );
        assert_eq!(
            GameAdapterId::SaintsRow3.large_address_aware_id("SaintsRowTheThird_DX11.exe"),
            "laa-saintsrowthethird_dx11"
        );
    }

    #[test]
    fn adoption_is_an_adapter_strategy()
    {
        assert_eq!(
            GameAdapterId::GtaIv.adopt_style(),
            AdoptStyle::Loose(&["plugins", "scripts"])
        );
        assert_eq!(
            GameAdapterId::GtaV.adopt_style(),
            AdoptStyle::Loose(&["mods", "scripts", "lml", "plugins"])
        );
        assert_eq!(
            GameAdapterId::SaintsRow2.adopt_style(),
            AdoptStyle::SaintsRow
        );
        assert_eq!(GameAdapterId::GtaSa.adopt_style(), AdoptStyle::ModLoader);
        assert_eq!(
            GameAdapterId::GtaIv.adopt_bootstrap_items()[0],
            ("GTAIV.exe", "GTAIV.exe")
        );
        assert!(GameAdapterId::GtaSa.adopt_bootstrap_items().is_empty());
        assert!(GameAdapterId::GtaV.adopt_uses_identity_roots());
        assert!(GameAdapterId::SaintsRow2.adopt_uses_identity_roots());
        // SR3 adopts the same `Mods/<name>` folders as SR2; it has no ModLoader.
        assert!(GameAdapterId::SaintsRow3.adopt_uses_identity_roots());
        assert!(GameAdapterId::SaintsRow3Remastered.adopt_uses_identity_roots());
        assert!(!GameAdapterId::GtaSa.adopt_uses_identity_roots());
        assert!(GameAdapterId::SaintsRow2.is_runtime_patch_folder("JUICED - Patch 1.9"));
        assert!(!GameAdapterId::SaintsRow2.is_runtime_patch_folder("MyMod"));
        assert!(!GameAdapterId::SaintsRow3.is_runtime_patch_folder("JUICED - Patch 1.9"));
    }

    #[test]
    fn catalog_and_patcher_rules_are_adapter_strategies()
    {
        assert!(GameAdapterId::GtaSa.uses_sa_compatibility_catalog());
        assert!(!GameAdapterId::GtaIv.uses_sa_compatibility_catalog());
        assert!(!GameAdapterId::SaintsRow2.uses_sa_compatibility_catalog());
        assert!(GameAdapterId::SaintsRow2.mod_folder_requires_patcher());
        assert!(!GameAdapterId::SaintsRow3.mod_folder_requires_patcher());
        assert!(!GameAdapterId::GtaSa.mod_folder_requires_patcher());
    }

    #[test]
    fn unknown_folder_placement_is_an_adapter_strategy()
    {
        let root = PathBuf::from("game");
        assert_eq!(
            GameAdapterId::GtaV.unknown_folder_target(&root, "menyooStuff", SourceShape::Folder),
            Some(root.join("menyooStuff"))
        );
        assert_eq!(
            GameAdapterId::GtaIv.unknown_folder_target(&root, "Some Mod/Main", SourceShape::Folder),
            Some(root.join("Some Mod/Main"))
        );
        assert_eq!(
            GameAdapterId::GtaSa.unknown_folder_target(&root, "menyooStuff", SourceShape::Folder),
            None
        );
        assert_eq!(
            GameAdapterId::GtaV.unknown_folder_target(&root, "menyooStuff", SourceShape::File),
            None
        );
        assert_eq!(
            GameAdapterId::GtaV.unknown_folder_target(&root, ".", SourceShape::Folder),
            None
        );
    }

    #[test]
    fn save_locations_and_scans_are_adapter_strategies()
    {
        let iv = GameAdapterId::GtaIv.save_locations();
        assert_eq!(iv.documents_folders.len(), DOCUMENT_FOLDER_COUNT);
        assert_eq!(
            iv.documents_folders[1],
            ["Rockstar Games", "EFLC"].as_slice()
        );
        assert!(GameAdapterId::GtaIv.save_folder_prefers_eflc(Some("eflc")));
        assert!(!GameAdapterId::GtaV.save_folder_prefers_eflc(Some("eflc")));
        let sr2 = GameAdapterId::SaintsRow2.save_locations();
        assert_eq!(
            sr2.local_app_data_folder.map(|folder| folder.join("/")),
            Some("THQ/Saints Row 2".to_string())
        );
        assert_eq!(
            GameAdapterId::GtaIv.save_scan_kind(),
            SaveScanKind::Star("sgta4")
        );
        assert_eq!(
            GameAdapterId::GtaV.save_scan_kind(),
            SaveScanKind::Star("sgta5")
        );
        assert_eq!(
            GameAdapterId::SaintsRow3Remastered.save_scan_kind(),
            SaveScanKind::SaintsRow3
        );
        assert_eq!(GameAdapterId::GtaSa.save_scan_kind(), SaveScanKind::Generic);
        assert_eq!(
            GameAdapterId::SaintsRow2.save_snapshot_kind(),
            SaveSnapshotKind::SaintsRow2
        );
        assert_eq!(
            GameAdapterId::SaintsRow3Remastered.save_snapshot_kind(),
            SaveSnapshotKind::SaintsRow3
        );
        assert_eq!(
            GameAdapterId::GtaIv.save_snapshot_kind(),
            SaveSnapshotKind::RockstarProfile
        );
        assert_eq!(
            GameAdapterId::GtaV.save_snapshot_kind(),
            SaveSnapshotKind::RockstarProfile
        );
        assert_eq!(
            GameAdapterId::GtaSa.save_snapshot_kind(),
            SaveSnapshotKind::Generic
        );
    }

    #[test]
    fn sa_vocabulary_rule_is_an_adapter_strategy()
    {
        assert!(!GameAdapterId::GtaSa.game_directories_only_below_root());
        assert!(!GameAdapterId::SaintsRow2.game_directories_only_below_root());
        assert!(GameAdapterId::GtaIv.game_directories_only_below_root());
        assert!(GameAdapterId::GtaV.game_directories_only_below_root());
    }

}
