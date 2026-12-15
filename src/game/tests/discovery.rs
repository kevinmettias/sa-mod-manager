//! Tests of install discovery: per-game detection, protected executables and the game root a typed folder resolves to.

use super::*;

#[test]
fn saints_row3_lists_alternate_launchers()
{
    let root = temp_root("sr3-exes");
    fs::write(root.join("SaintsRowTheThird.exe"), b"exe").expect("write fixture");
    fs::write(root.join("SaintsRowTheThird_DX11.exe"), b"exe").expect("write fixture");
    fs::write(root.join("game_launcher.exe"), b"exe").expect("write fixture");
    let install = discover_install_at(&root).expect("SR3 is detected");
    assert_eq!(install.adapter, GameAdapterId::SaintsRow3);
    let executables = &install.variants.first().expect("an SR3 variant").executables;
    assert!(executables.contains(&"SaintsRowTheThird.exe".to_string()));
    assert!(executables.contains(&"SaintsRowTheThird_DX11.exe".to_string()));
    assert!(executables.contains(&"game_launcher.exe".to_string()));
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn every_executable_an_adapter_launches_is_protected_from_mod_copies()
{
    // A run and a bootstrap install never copy over an executable a game
    // adapter recognises: the list says so, but it was kept by hand and
    // missed Saints Row: The Third's game_launcher.exe, which the adapter
    // launches, so a package carrying one replaced the game's own.
    use crate::prelude::FixtureValue;
    let installs: &[&[&str]] = &[
        &["gta_sa.exe"],
        &["gta-sa.exe"],
        &["GTAIV.exe", "EFLC.exe", "PlayGTAIV.exe"],
        &["GTA5.exe", "PlayGTAV.exe"],
        &["GTA5_Enhanced.exe"],
        &["SR2_pc.exe"],
        &["SaintsRowTheThird.exe", "SaintsRowTheThird_DX11.exe", "game_launcher.exe"],
        &["SRTTR.exe"],
    ];
    let protected = crate::constants::game_executable_names();
    for (index, executables) in installs.iter().enumerate()
    {
        let root = temp_root(&format!("protected-executables-{index}"));
        for name in executables.iter()
        {
            fs::write(root.join(name), b"exe").fixture("write the executable");
        }
        let install = discover_install_at(&root).fixture("the install is detected");
        for executable in install.variants.iter().flat_map(|variant| variant.executables.iter())
        {
            assert!(
                protected.contains(&executable.to_ascii_lowercase().as_str()),
                "{executable} ({:?}) is launched by its adapter but not protected",
                install.adapter
            );
        }
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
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
fn a_game_folder_typed_with_a_trailing_backslash_inside_quotes_is_found()
{
    // `--game "F:\Games\GTA San Andreas\"` reaches the program as
    // `F:\Games\GTA San Andreas"`: on Windows the backslash before the
    // closing quote escapes it. The folder was then not an install, and
    // with arguments after it the open quote swallowed them as well.
    let root = temp_root("quoted_game_root");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let typed = root.display().to_string();
    for argument in quoted_game_folder_arguments(&typed)
    {
        assert_eq!(install_root_for(Path::new(&argument)), root, "{argument}");
    }
    assert_eq!(install_root_for(&root), root, "a plain folder is unchanged");
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// The quote character the fixture types around a game folder.
pub(super) const CLOSING_QUOTE: char = '"';

/// How many argument spellings the fixture tries.
pub(super) const GAME_FOLDER_ARGUMENT_COUNT: usize = 2;

/// The two ways the fixture types a game folder with a trailing backslash.
pub(super) fn quoted_game_folder_arguments(typed: &str) -> [String; GAME_FOLDER_ARGUMENT_COUNT]
{
return [
    format!("{typed}{CLOSING_QUOTE}"),
    format!("{typed}{CLOSING_QUOTE} --profile racing"),
];
}

#[test]
fn a_relative_game_folder_is_resolved_against_the_working_folder_once()
{
    // `--game .` was kept relative, so every path the manager recorded from
    // it named other files once read from another working folder.
    let here = env::current_dir().expect("the working folder");
    assert_eq!(install_root_for(Path::new(".")), here);
    let typed = Path::new("relative-game-folder");
    let resolved = install_root_for(typed);
    assert!(resolved.is_absolute(), "{}", resolved.display());
    assert_eq!(resolved, here.join(typed));
}

#[test]
fn detects_sa_iv_ce_and_saints_row_fixtures()
{
    let root = temp_root("detect");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let sa = discover_install_at(&root).expect("SA is detected");
    assert_eq!(sa.adapter, GameAdapterId::GtaSa);
    assert_eq!(sa.variants.first().expect("an SA variant").id, "sa-1.0"); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats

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
    let iv_variant = iv.variants.first().expect("a GTA IV variant");
    assert_eq!(iv_variant.id, "iv-ce");
    assert_eq!(iv_variant.episodes, vec!["The Lost and Damned".to_string()]);

    let sr_root = temp_root("sr2");
    fs::write(sr_root.join("SR2_pc.exe"), b"exe").expect("write fixture");
    let sr = discover_install_at(&sr_root).expect("SR2 is detected");
    assert_eq!(sr.adapter, GameAdapterId::SaintsRow2);

    fs::remove_dir_all(&root).expect("remove fixture");
    fs::remove_dir_all(&sr_root).expect("remove fixture");
}

pub(super) fn temp_root(name: &str) -> PathBuf
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-game-{name}-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("the test fixture is created before this assertion reads it");
    return root;
}
