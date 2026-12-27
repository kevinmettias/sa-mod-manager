//! Tests for readme lines that name a loader's folder: scripts, plugins, CLEO, `ModLoader` and `gta3.img`.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn a_gta_v_readme_naming_lennys_mod_loader_is_not_san_andreas_modloader()
{
    // "Mod loader" in a readme meant San Andreas's ModLoader whatever the
    // game. GTA V has no ModLoader and maps that target to the game root,
    // so an LML vehicle went to the root instead of the lml tree.
    let root = test_root("gtav_lml");
    fs::write(root.join("GTA5.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("car.zip");
    write_zip_package(
        &package,
        &[
            ("ReadMe.txt", "Copy the MyCar folder into your lml folder (Lenny's Mod Loader)\n"),
            ("MyCar/install.xml", "<install/>"),
            ("MyCar/stream/car.yft", "yft"),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    assert!(
        report
            .readme_instructions
            .iter()
            .all(|instruction| instruction.target.as_deref() != Some("modloader")),
        "no San Andreas ModLoader target on GTA V: {:?}",
        report
            .readme_instructions
            .iter()
            .map(|instruction| &instruction.target)
            .collect::<Vec<_>>()
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_readme_naming_the_scripts_folder_places_the_plugin_there()
{
    // San Andreas' ASI loaders read plugins from the game folder and from
    // `scripts/`. "Copy SkyGfx.asi to the scripts folder" resolved its
    // target through the adapter, whose San Andreas `scripts` placement
    // was the game folder itself, so the plugin and its ini landed beside
    // gta_sa.exe. A copy already in `scripts/` then loaded twice.
    let root = test_root("readme_scripts_folder");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("SkyGfx.zip");
    write_zip_package(
        &package,
        &[
            ("Pack/SkyGfx.asi", "asi"),
            ("Pack/SkyGfx.ini", "ini"),
            ("Pack/readme.txt", "Put SkyGfx.asi and SkyGfx.ini in the scripts folder.\n"),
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
    let targets: Vec<String> = plan
        .operations
        .iter()
        .map(|operation| format!("{} -> {}", operation.source_root, operation.target_root.display()))
        .collect();
    assert!(!plan.operations.is_empty(), "the plugin is planned");
    assert!(
        plan.operations.iter().all(|operation| operation.target_root == root.join("scripts")),
        "the plugin and its ini go to scripts/: {targets:?}"
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_readme_naming_the_plugins_folder_installs_the_plugin_there()
{
    // "Copy IVTrainer.asi into your plugins folder" lost its folder: only
    // `.../plugins` spelled as a path was read as one, so the plugin went
    // to the game root. GTA IV's ASI loaders read plugins/, and Ultimate
    // ASI Loader reads it in every game.
    let root = test_root("plugins_folder_readme");
    fs::write(root.join("GTAIV.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("trainer.zip");
    write_zip_package(
        &package,
        &[
            ("IVTrainer/IVTrainer.asi", "asi"),
            ("IVTrainer/readme.txt", "Copy IVTrainer.asi into your plugins folder.\n"),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let copy = report
        .readme_instructions
        .iter()
        .find(|instruction| instruction.text.contains("plugins folder"))
        .expect("the copy line is read as an instruction");
    assert_eq!(copy.target.as_deref(), Some("plugins"), "{}", copy.text);

    // CLEO's own plugin folder is not this one, in the game that has both.
    fs::remove_file(root.join("GTAIV.exe")).expect("the fixture game was written above");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("the test fixture is created before this assertion reads it");
    let cleo_package = root.join("cleo-plugin.zip");
    write_zip_package(
        &cleo_package,
        &[
            ("Pack/Pack.cleo", "cleo"),
            ("Pack/readme.txt", "Copy Pack.cleo into your cleo_plugins folder.\n"),
        ],
    );
    let report = analyze_package(&cleo_package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let cleo_targets: Vec<Option<&str>> =
        report.readme_instructions.iter().map(|instruction| instruction.target.as_deref()).collect();
    assert!(!cleo_targets.contains(&Some("plugins")), "{cleo_targets:?}");
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_readme_naming_a_cleo_subfolder_installs_into_that_subfolder()
{
    // "Copy Pack.cleo into your cleo_plugins folder" installed into CLEO/:
    // the mention of CLEO was read first, and the subfolder CLEO 5 loads
    // plugins from was lost unless the line spelled out CLEO/cleo_plugins.
    let root = test_root("cleo_subfolder_readme");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let cases = [
        ("plugin.zip", "Pack/Pack.cleo", "Copy Pack.cleo into your cleo_plugins folder.\n", "cleo_plugins"),
        ("text.zip", "Pack/Pack.fxt", "Put Pack.fxt in the cleo_text folder.\n", "cleo_text"),
        // "The CLEO plugins" names files; the folder named is CLEO.
        ("files.zip", "Pack/Pack.cleo", "Copy the CLEO plugins into your CLEO folder.\n", "CLEO"),
    ];
    for (name, payload, readme, expected) in cases
    {
        let package = root.join(name);
        write_zip_package(&package, &[(payload, "x"), ("Pack/readme.txt", readme)]);
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let targets: Vec<Option<&str>> =
            report.readme_instructions.iter().map(|instruction| instruction.target.as_deref()).collect();
        assert!(targets.contains(&Some(expected)), "{readme}: {targets:?}");
    }
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_cleo_plugin_goes_where_the_installed_cleo_loads_it()
{
    // `.cleo` plugins always went to CLEO/cleo_plugins, CLEO 5's folder.
    // CLEO 4 loads plugins only from CLEO/ itself, so on a CLEO 4 game the
    // plugin never loaded and every script needing it failed. CLEO 5
    // still reads CLEO/ as its legacy location, but keeps cleo_plugins
    // as its own; a game without CLEO yet gets CLEO 5's layout.
    let cases = [
        ("cleo4", vec!["CLEO.asi", "CLEO/cleo_text/x.fxt"], vec!["CLEO"]),
        ("cleo5", vec!["cleo.asi", "CLEO/cleo_plugins/SA.Math.cleo"], vec!["CLEO", "cleo_plugins"]),
        ("none", Vec::new(), vec!["CLEO", "cleo_plugins"]),
    ];
    for (name, installed, expected) in cases
    {
        let root = test_root(&format!("cleo_plugin_target_{name}"));
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        for file in installed
        {
            let path = root.join(file);
            fs::create_dir_all(path.parent().expect("a fixture file has a folder"))
                .expect("the test fixture is created before this assertion reads it");
            fs::write(&path, b"installed").expect("the test fixture is created before this assertion reads it");
        }
        let package = root.join("plugin.zip");
        write_zip_package(&package, &[("IniFiles.cleo", "plugin")]);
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
        let expected_target = expected.iter().fold(root.clone(), |path, part| path.join(part));

        assert_eq!(targets, vec![expected_target], "{name}");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }
}

#[test]
fn readme_maps_loose_model_files_to_modloader_gta3_img()
{
    let root = test_root("readme_loose_models");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("vehicle.zip");
    write_zip_package(
        &package,
        &[
            ("README.txt", "Copy the files into gta3.img."),
            ("models/infernus.dff", "model"),
            ("models/infernus.txd", "texture"),
        ],
    );

    let report = analyze_package(&package, &root).fixture("the test fixture is created before this assertion reads it");
    let options = CommandOptions {
        game_root: root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let plan = build_install_plan(&report, &options);

    let [instruction] = report.readme_instructions.as_slice() else {
        panic!("expected one readme instruction, got {}", report.readme_instructions.len());
    };
    assert_eq!(instruction.source.as_deref(), Some("models"));
    // The analysis names the mod's own gta3.img; the plan resolves it to
    // the mod's ModLoader folder (the one every other root of it uses).
    assert_eq!(
        instruction.target.as_deref(),
        Some("modloader/gta3.img")
    );
    assert!(instruction.confidence >= REVIEW_CONFIDENCE_ASSERTION);
    let [operation] = plan.operations.as_slice() else {
        panic!("expected one operation, got {}", plan.operations.len());
    };
    assert_eq!(operation.source_root, "models");
    assert_eq!(
        operation.target_root,
        root.join("modloader")
            .join(crate::settings::mod_folder_name(&plan.package_id))
            .join("gta3.img")
    );
    remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn a_readme_gta3_img_copy_lands_in_the_mods_own_loader_folder()
{
    // The target was fixed at analysis time from the analysed path's
    // name. Re-analysing the library copy (an option change, a nested
    // archive) names it `source`, so every such mod shared one
    // modloader/source/gta3.img, apart from its own ModLoader folder.
    let root = test_root("readme_gta3_library_copy");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("source");
    fs::create_dir_all(package.join("models")).fixture("create fixture");
    fs::write(package.join("README.txt"), "Copy the files into gta3.img.").fixture("write fixture");
    fs::write(package.join("models").join("infernus.dff"), b"model").fixture("write fixture");
    fs::write(package.join("models").join("infernus.txd"), b"texture").fixture("write fixture");
    let report = analyze_package(&package, &root).fixture("analyze");
    let options = CommandOptions {
        game_root: root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };

    let plan = build_install_plan_with_id(&report, &options, Some("vehicle"));

    let loader = root
        .join("modloader")
        .join(crate::settings::mod_folder_name("vehicle"));
    let [operation] = plan.operations.as_slice() else {
        panic!("expected one operation: {:#?}", describe_plan(&plan));
    };
    assert_eq!(operation.target_root, loader.join("gta3.img"));
    remove_directory_if_exists(&root).fixture("remove fixture");
}

#[test]
fn a_modloader_folder_phrase_still_names_the_tree()
{
    let root = test_root("modloader_phrase");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .fixture("the test fixture is created before this assertion reads it");
    let package = root.join("sounds.zip");
    write_zip_package(
        &package,
        &[
            ("to modloader/Vehicle Sounds/data/audio.dat", "audio"),
            ("to SA folder/gta_sa.exe", "exe"),
        ],
    );
    let report = analyze_package(&package, &root)
        .fixture("the test fixture is created before this assertion reads it");
    assert!(
        report.install_candidates.iter().any(|candidate| candidate
            .component_paths
            .contains(&Component::MODLOADER_CONTENT)),
        "the phrased folder is ModLoader content"
    );
    assert!(
        report
            .manual_payloads
            .iter()
            .any(|payload| payload.path.ends_with("gta_sa.exe")
                && payload.tool == "game executable"),
        "the bundled executable is still a manual step"
    );
    remove_directory_if_exists(&root)
        .fixture("the test fixture is created before this assertion reads it");
}
