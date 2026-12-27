//! Tests for readmes that reject `ModLoader` or offer a method for players without it.

use super::*;

#[test]
fn a_readme_that_rejects_modloader_places_the_payload_in_the_game_tree()
{
    let root = test_root("modloader_veto");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("veto.zip");
    write_zip_package(
        &package,
        &[
            (
                "Readme (or die).txt",
                "Extract the files to your GTA SA folder (not compatible with ModLoader installation).\n",
            ),
            ("FirstPerson.asi", "asi"),
            ("FirstPerson.ini", "ini"),
            ("data/fonts/fp_font.dat", "dat"),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let strategies: Vec<&str> = report
        .install_candidates
        .iter()
        .map(|candidate| candidate.target_strategy.as_str())
        .collect();
    assert!(
        strategies.iter().all(|strategy| !strategy.contains("modloader")),
        "the readme veto removes every loader root: {strategies:?}"
    );
    let whole_package = report
        .install_candidates
        .iter()
        .find(|candidate| candidate.source_root == ".")
        .expect("the payload is one game-tree root");
    assert!(
        whole_package.component_paths.contains(&Component::ASI),
        "the absorbed ASI evidence is kept: {:?}",
        whole_package.component_paths
    );
    assert!(
        !report
            .install_candidates
            .iter()
            .any(|candidate| candidate.source_root == "FirstPerson.asi"),
        "a file already covered by the whole-package root is not planned twice"
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_readme_offering_a_method_without_modloader_keeps_the_modloader_one()
{
    // "Copy the folder from \"With ModLoader\" into modloader, or use IMG
    // Tool with the files in \"Without ModLoader\"" offers two methods.
    // "without modloader" was read as the readme ruling ModLoader out, so
    // every candidate lost its ModLoader target: the IMG files were then
    // planned loose into the game folder itself, where nothing reads them.
    // Said with no other mention of ModLoader, it still rules it out.
    let root = test_root("without_modloader_alternative");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let analyze = |name: &str, readme: &str| {
        let package = root.join(name);
        write_zip_package(
            &package,
            &[
                ("With ModLoader/Better Infernus/infernus.dff", "dff"),
                ("With ModLoader/Better Infernus/infernus.txd", "txd"),
                ("Without ModLoader/models/infernus.dff", "dff"),
                ("Without ModLoader/models/infernus.txd", "txd"),
                ("readme.txt", readme),
            ],
        );
        return analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
    };
    let is_vetoed = |report: &PackageReport| {
        return report
            .install_candidates
            .iter()
            .any(|candidate| candidate.target_strategy.contains("vetoed"));
    };

    let report = analyze(
        "Alternatives.zip",
        "Installation: copy the folder from \"With ModLoader\" into modloader, or use IMG Tool with the files in \"Without ModLoader\".\n",
    );
    assert!(!is_vetoed(&report), "both methods are offered");
    let options = CommandOptions {
        game_root: root.clone(),
        profile: "default".to_string(),
        includes: ["Without ModLoader/models".to_string()].into_iter().collect(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let plan = build_install_plan(&report, &options);
    assert!(
        !plan.operations.iter().any(|operation| operation.target_root == root),
        "the IMG files are not dropped loose into the game folder"
    );

    let report = analyze("Direct.zip", "This version works without ModLoader. Copy models into your game folder.\n");
    assert!(is_vetoed(&report), "without any other mention the loader is ruled out");
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn the_steps_for_players_without_modloader_are_not_applied()
{
    // A readme offering two methods ("Installation (Mod Loader): copy
    // the folder to modloader" and "Installation (without Mod Loader):
    // replace the files in gta3.img") had its second method applied over
    // the first: the folder went into modloader/<mod>/gta3.img, the
    // archive route for players who do not use ModLoader.
    let root = test_root("without_modloader_section");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("roads.zip");
    write_zip_package(
        &package,
        &[
            (
                "Pack/readme.txt",
                "Installation (Mod Loader):\n- copy the \"Better Roads\" folder to modloader\n\nInstallation (without Mod Loader):\n- replace the files in gta3.img\n",
            ),
            ("Pack/Better Roads/road.txd", "t"),
            ("Pack/Better Roads/road.dff", "d"),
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
    let targets: Vec<PathBuf> = plan.operations.iter().map(|operation| operation.target_root.clone()).collect();

    assert_eq!(targets, vec![root.join("modloader").join("100_roads")], "the ModLoader method applies");
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}
