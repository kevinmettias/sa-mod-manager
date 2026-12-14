//! Tests for where loose payload lands: loader folders, `pc/textures`, ENB presets and install trees beside uninstall trees.

use super::*;

#[test]
fn a_loose_modloader_data_file_installs_into_the_mods_loader_folder()
{
    // A handling mod ships a bare `handling.cfg`. ModLoader's std.data
    // reads it by name anywhere in a mod folder, as std.stream reads a
    // loose .dff, but no rule recognised a loose data file: the package
    // was left as a manual placement and installed nothing.
    let root = test_root("loose_data_file");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("Realistic Handling.zip");
    write_zip_package(
        &package,
        &[
            ("Realistic Handling/handling.cfg", "; handling"),
            ("Realistic Handling/vehicles.ide", "cars"),
            (
                "Realistic Handling/readme.txt",
                "Replace handling.cfg in your GTA SA data folder with the one included.",
            ),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let options = CommandOptions {
        game_root: root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let plan = build_install_plan(&report, &options);
    let loader = root.join("modloader");
    let installed = plan
        .operations
        .iter()
        .any(|operation| operation.source_root == "Realistic Handling" && operation.target_root.starts_with(&loader));
    let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
    assert!(installed, "the data files go to the mod's ModLoader folder: {sources:?}");
    assert!(report.manual_payloads.is_empty(), "nothing is left to place by hand");
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn an_enb_preset_installs_its_enbseries_folder()
{
    // ENB reads its shaders and per-weather settings from an `enbseries`
    // folder beside the game executable. The root files of a preset were
    // installed, but the folder fell to manual placement (and a shader in
    // it named like a root file would have been flattened onto the root),
    // so the preset ran without its effects.
    let root = test_root("enb_folder");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("Enb.zip");
    write_zip_package(
        &package,
        &[
            ("ENB/enbseries.ini", "[a]"),
            ("ENB/enblocal.ini", "[b]"),
            ("ENB/enbseries/effect.fx", "fx"),
            ("ENB/enbseries/enbeffect.fx", "fx"),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let options = CommandOptions {
        game_root: root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let plan = build_install_plan(&report, &options);
    let placements: Vec<_> = plan
        .operations
        .iter()
        .map(|operation| (&operation.source_root, &operation.target_root))
        .collect();
    let folder = plan
        .operations
        .iter()
        .find(|operation| operation.target_root == root.join("enbseries"));
    let shaders = ["effect.fx", "enbeffect.fx"];
    assert_eq!(folder.map(|operation| operation.file_count), Some(shaders.len()), "{placements:?}");
    assert!(
        !plan.operations.iter().any(|operation| operation.source_root.ends_with("enbseries/enbeffect.fx")),
        "the folder's shaders stay in it: {placements:?}"
    );
    assert!(
        !report.manual_payloads.iter().any(|payload| payload.path.contains("enbseries/")),
        "nothing is left to place by hand: {:?}",
        report.manual_payloads
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_lenny_mod_loader_package_installs_into_lml()
{
    // Lenny's Mod Loader reads each mod's loose files from lml/<mod>/: an
    // install.xml and replacement models and textures (`stream/*.yft`).
    // GTA V declared no loose overlay folder, so the .yft read as archive
    // content for OpenIV and install.xml as a manual placement: a typical
    // LML mod imported with nothing to install.
    let root = test_root("lml_package");
    fs::write(root.join("GTA5.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("lml.zip");
    write_zip_package(
        &package,
        &[("lml/CoolMod/install.xml", "<xml/>"), ("lml/CoolMod/stream/car.yft", "yft")],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let options = CommandOptions {
        game_root: root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let plan = build_install_plan(&report, &options);
    let targets: Vec<PathBuf> = plan.operations.iter().map(|operation| operation.target_root.clone()).collect();

    let manual: Vec<&str> = report.manual_payloads.iter().map(|payload| payload.path.as_str()).collect();
    assert!(manual.is_empty(), "nothing is left to OpenIV or by hand: {manual:?}");
    assert!(!targets.is_empty(), "the mod installs");
    assert!(
        targets.iter().all(|target| target.starts_with(root.join("lml").join("CoolMod"))),
        "{targets:?}"
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_gta_iv_loose_texture_replacement_is_copied_into_pc_textures()
{
    // GTA IV keeps its HUD, font and loading-screen textures loose in
    // pc/textures/, and a mod replacing one ships it at that path. The
    // .wtd fell to the OpenIV rule ("game archive content must be inserted
    // with OpenIV") though no archive is involved, and nothing installed.
    let root = test_root("iv_loose_textures");
    fs::write(root.join("GTAIV.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("screens.zip");
    write_zip_package(&package, &[("Screens/pc/textures/loadingscreens.wtd", "wtd")]);
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let options = CommandOptions {
        game_root: root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let plan = build_install_plan(&report, &options);

    let manual: Vec<&str> = report.manual_payloads.iter().map(|payload| payload.path.as_str()).collect();
    assert!(manual.is_empty(), "no OpenIV step for a loose file: {manual:?}");
    let targets: Vec<PathBuf> = plan.operations.iter().map(|operation| operation.target_root.clone()).collect();
    assert_eq!(targets, vec![root.join("pc")], "the package's pc/ tree lands on the game's");
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_lone_timecyc_installs_into_its_modloader_folder()
{
    // A timecyc (weather) mod is often its timecyc.dat alone. ModLoader
    // reads it by name from a mod folder, as it reads handling.cfg; but
    // only data files ModLoader merges were recognised loose, so the
    // file was left as a manual placement and the mod installed nothing.
    let root = test_root("lone_timecyc");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("weather.zip");
    write_zip_package(&package, &[("timecyc.dat", "weather"), ("popcycle.dat", "people")]);
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let options = CommandOptions {
        game_root: root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let plan = build_install_plan(&report, &options);

    let manual: Vec<&str> = report.manual_payloads.iter().map(|payload| payload.path.as_str()).collect();
    assert!(manual.is_empty(), "nothing is left to place by hand: {manual:?}");
    let targets: Vec<PathBuf> = plan.operations.iter().map(|operation| operation.target_root.clone()).collect();
    assert!(!targets.is_empty(), "the mod installs");
    assert!(targets.iter().all(|target| target.starts_with(root.join("modloader"))), "{targets:?}");
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn drivev_style_package_separates_install_uninstall_and_destinations()
{
    // Real shape: E:/Mods/Gta 5/gameplay/ab5ad3-DriveV 7.0 — an Install
    // and Uninstall OpenIV package, a FiveM resource folder, and Optional
    // Traffic Edits holding the game's originals under Uninstall/. The
    // readme gives the archive destination for the traffic files.
    let root = test_root("drivev_shape");
    fs::write(root.join("GTA5.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("drivev.zip");
    write_zip_package(
        &package,
        &[
            ("Install.oiv", "PK"),
            ("Uninstall.oiv", "PK"),
            ("FiveM/vehicles.meta", "<xml/>"),
            ("FiveM/__resource.lua", "resource"),
            ("Optional Traffic Edits/popcycle.dat", "traffic"),
            (
                "Optional Traffic Edits/Uninstall/popcycle.dat",
                "original",
            ),
            (
                "Installation readme.txt",
                "Optional Traffic Edits installation path : Mods/Update/update.rpf/common/data/
",
            ),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let payload = |suffix: &str| {
        report
            .manual_payloads
            .iter()
            .find(|payload| payload.path.ends_with(suffix))
    };
    assert_eq!(
        payload("Install.oiv").map(|payload| payload.tool.as_str()),
        Some("OpenIV")
    );
    assert_eq!(
        payload("Uninstall.oiv").map(|payload| payload.tool.as_str()),
        Some("uninstall")
    );
    assert_eq!(
        payload("Optional Traffic Edits/popcycle.dat")
            .map(|payload| payload.tool.as_str()),
        Some("OpenIV"),
        "the readme-declared archive destination makes this an OpenIV step"
    );
    assert_eq!(
        payload("Optional Traffic Edits/Uninstall/popcycle.dat")
            .map(|payload| payload.tool.as_str()),
        Some("uninstall"),
        "the originals under Uninstall/ are removal steps"
    );
    assert!(report
        .option_groups
        .iter()
        .any(|option| option == "Optional Traffic Edits"));
    remove_directory_if_exists(&root)
        .expect("the test fixture is created before this assertion reads it");
}
