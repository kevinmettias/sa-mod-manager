//! Finding game installs on disk: per-game executable detection, nested Steam roots and the game root a user-supplied path resolves to.

use super::{log_warn, Path, GameInstall, GameAdapterId, GameVariant, StrategySelection, fs, PathBuf, safe_name};

/// Inspect one directory as a game root (or a Steam wrapper containing a nested
/// game root). Returns `None` when no supported executable is present.
pub(crate) fn discover_install_at(root: &Path) -> Option<GameInstall>
{
    return matching_installs(root).into_iter().next();
}

/// Every compiled adapter whose install markers are present at `root`, in the
/// historical precedence order. One root normally matches at most one; more
/// than one is an ambiguous resolution, not a silent first-wins choice.
pub(crate) fn matching_installs(root: &Path) -> Vec<GameInstall>
{
    let mut installs = Vec::new();
    if !root.is_dir()
    {
        return installs;
    }
    for install in [
        discover_gta_sa(root),
        discover_gta_iv(root),
        discover_gta_v(root),
        discover_saints_row(root),
    ]
    .into_iter()
    .flatten()
    {
        installs.push(install);
    }
    return installs;
}

pub(super) fn discover_gta_sa(root: &Path) -> Option<GameInstall>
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
            strategies: StrategySelection::for_adapter(GameAdapterId::GtaSa),
            evidence: vec![format!("executable: {exe}")],
        }],
        evidence: vec![format!("executable: {exe}")],
    });
}

pub(super) fn discover_gta_iv(root: &Path) -> Option<GameInstall>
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
        strategies: StrategySelection::for_adapter(GameAdapterId::GtaIv),
        evidence,
    });
    if game_root.join("EFLC.exe").is_file()
    {
        variants.push(GameVariant {
            id: "eflc".to_string(),
            display_name: "Episodes from Liberty City".to_string(),
            executables: vec!["EFLC.exe".to_string()],
            episodes: episodes.clone(),
            strategies: StrategySelection::for_adapter(GameAdapterId::GtaIv),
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

pub(super) fn discover_gta_v(root: &Path) -> Option<GameInstall>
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
            strategies: StrategySelection::for_adapter(GameAdapterId::GtaV),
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
            strategies: StrategySelection::for_adapter(GameAdapterId::GtaV),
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

pub(super) fn discover_saints_row(root: &Path) -> Option<GameInstall>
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
            strategies: StrategySelection::for_adapter(adapter),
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
    if let Some(install) = discover_install_at(&path)
    {
        return PathBuf::from(install.root);
    }
    if let Some(external) = crate::game::GameContext::resolve(&path).external_install()
    {
        return external.root;
    }
    return path;
}

/// A folder typed on the Windows command line as `"F:\Games\GTA SA\"` arrives as
/// `F:\Games\GTA SA"`: the backslash before the closing quote escapes it, and
/// the still-open quote takes every later argument into the same one. No
/// Windows path holds a `"`, so the folder is the text before it; what was
/// swallowed after it is lost, and said so.
pub(super) fn without_stray_quote(path: &Path) -> PathBuf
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

pub(super) fn install_id(adapter: GameAdapterId, root: &Path) -> String
{
    return safe_name(&format!("{}-{}", adapter.as_str(), root.display()));
}
