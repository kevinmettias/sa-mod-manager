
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
    // Journals, run records and printed commands name game files by the game
    // root: a relative one (`--game .`) read from another working folder named
    // other files, so a run prepared with it could not be cleaned up elsewhere.
    let path = crate::reporting::absolute_path(without_stray_quote(path));
    return discover_install_at(&path)
        .map(|install| PathBuf::from(install.root))
        .unwrap_or(path);
}


/// A folder typed on the Windows command line as `"F:\Games\GTA SA\"` arrives as
/// `F:\Games\GTA SA"`: the backslash before the closing quote escapes it, and
/// the still-open quote takes every later argument into the same one. No
/// Windows path holds a `"`, so the folder is the text before it; what was
/// swallowed after it is lost, and said so.
fn without_stray_quote(path: &Path) -> PathBuf
{
    let Some(text) = path.to_str() else {
        return path.to_path_buf();
    };
    let Some((folder, rest)) = text.split_once('"') else {
        return path.to_path_buf();
    };
    let rest = rest.trim_matches(|character: char| character.is_whitespace() || character == '"');
    if !rest.is_empty()
    {
        log_warn!(
            "the folder `{folder}` ended in a backslash before its closing quote, which escapes it; \
             `{rest}` was read as part of it and ignored: drop the trailing backslash"
        );
    }
    return PathBuf::from(folder.trim_end());
}

/// Whether a compatibility-catalog rule scoped to `scope` (an adapter id, or
/// none) is about the game `install`. A scoped rule applies to that game
/// alone; an unscoped one belongs to the SA catalog, whose rules encode SA
/// runtime semantics, so another game never matches one by coincidence. An
/// install the manager cannot identify (`None`) is treated as San Andreas, the
/// catalog's home.
pub(crate) fn is_compat_rule_applicable(install: Option<&GameInstall>, scope: Option<&str>) -> bool
{
    let adapter = install
        .map(|install| install.adapter)
        .unwrap_or(GameAdapterId::GtaSa);
    return match scope
    {
        Some(scope) => scope.trim().eq_ignore_ascii_case(adapter.as_str()),
        None => adapter.has_sa_compatibility_catalog_use(),
    };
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

fn addon_package_reason(path: &str) -> Option<String>
{
    let folder = addon_package_folder(path)?;
    return Some(format!(
        "add-on DLC folder `{folder}`: copy it under mods/update/x64/dlcpacks/ (or insert `{folder}/dlc.rpf` with OpenIV), then add `<item>dlcpacks:/{folder}/</item>` to dlclist.xml with OpenIV"
    ));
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

    /// Whether `path` is an add-on pack the game loads only once `dlclist.xml`
    /// lists it. Copying its `dlc.rpf` into place does not list it, so that
    /// stays a manual step. A pack the install already ships under the name
    /// replaces an official pack, which the list names already.
    pub(crate) fn needs_pack_listing(self, game_root: &Path, path: &str) -> bool
    {
        if !matches!(self, GameAdapterId::GtaV)
        {
            return false;
        }
        let Some(folder) = addon_package_folder(path) else {
            return false;
        };
        return !game_root.join(GTA_V_OFFICIAL_PACKS).join(folder).is_dir();
    }
}

/// Where a GTA V install keeps its official DLC packs.
const GTA_V_OFFICIAL_PACKS: &str = "update/x64/dlcpacks";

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

fn install_id(adapter: GameAdapterId, root: &Path) -> String
{
    return safe_name(&format!("{}-{}", adapter.as_str(), root.display()));
}

/// A runtime log whose tail helps explain a failed run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RuntimeLogFile
{
    pub(crate) path: &'static str,
    pub(crate) lines: usize,
}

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
/// Runtime-log strategy: the loader/script-hook logs a failed run writes,
/// with how many tail lines the doctor keeps. Saints Row reports the GTA SA
/// runtime logs as its fallback until it has dedicated tails.
impl GameAdapterId
{
    pub(crate) fn runtime_log_files(self) -> &'static [RuntimeLogFile]
    {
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
