//! Tests for readme placements that replace the detector's loader mirror, and stale ones that must not.

use super::*;

#[test]
fn a_readme_placed_folder_replaces_the_loader_mirror()
{
    let root = test_root("readme_placement");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("enb.zip");
    write_zip_package(
        &package,
        &[
            (
                "Mod/Installation.txt",
                "Installation:\nENG:\n-Copy the contents the \"-Main\" in your GTA San Andreas\n",
            ),
            ("Mod/-Main/enbseries.asi", "asi"),
            ("Mod/-Main/enbseries.ini", "[GLOBAL]\nUseEffect=true\n"),
            ("Mod/-Main/d3d9.dll", "proxy"),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let copy = report
        .readme_instructions
        .iter()
        .find(|instruction| instruction.source.as_deref().is_some_and(|source| source.ends_with("-Main")))
        .expect("the install sentence names -Main");
    assert_eq!(copy.target.as_deref(), Some("."));
    assert!(
        copy.confidence >= crate::settings::readme_auto_confidence(),
        "the sentence is confident enough to act on: {}",
        copy.confidence
    );
    let placed = report
        .install_candidates
        .iter()
        .find(|candidate| candidate.source_root.ends_with("-Main"))
        .expect("the folder has a candidate");
    assert_eq!(
        placed.target_strategy,
        super::super::super::README_PLACEMENT_TARGET_STRATEGY,
        "the loader mirror is replaced by the readme placement"
    );
    assert_eq!(
        placed.file_count, SAMPLE_TWO,
        "the whole folder is one root; the runtime DLL stays out of ordinary copies"
    );
    assert!(
        !placed
            .file_paths
            .iter()
            .any(|path| path.ends_with("d3d9.dll")),
        "loader proxies are runtime content, not ordinary folder files"
    );
    assert!(
        report
            .context_hints
            .iter()
            .any(|hint| hint.contains("loader mirror was dropped"))
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_readme_named_loader_folder_lands_where_its_overlay_does()
{
    // "Copy the modloader folder from Main" named `Main/modloader`, which
    // holds one mod folder. Detection installs that folder's contents into
    // the package's ModLoader folder, as it does the selected HD option's
    // `modloader/Pack`; the readme's whole `modloader` copy kept the extra
    // `Pack/` level, so the HD car.txd landed beside the main one instead
    // of replacing it, and ModLoader picked between the two. Routed onto
    // the main file, the option must also copy after it.
    let root = test_root("readme_loader_overlay");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("HdOverlay.zip");
    write_zip_package(
        &package,
        &[
            ("Pack/Main/modloader/Pack/car.dff", "main dff"),
            ("Pack/Main/modloader/Pack/car.txd", "main txd"),
            ("Pack/Optional/HD Textures/modloader/Pack/car.txd", "hd txd"),
            (
                "Pack/readme.txt",
                "Installation:\nCopy the modloader folder from Main to your game folder.",
            ),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let options = CommandOptions {
        game_root: root.clone(),
        profile: "default".to_string(),
        includes: ["Pack/Optional".to_string()].into_iter().collect(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let mut plan = build_install_plan(&report, &options);
    crate::planning::sort_operations_for_apply(&mut plan);
    let copies = [
        "Pack/Main/modloader/Pack/car.txd",
        "Pack/Optional/HD Textures/modloader/Pack/car.txd",
    ];
    let destinations: Vec<PathBuf> = copies
        .iter()
        .filter_map(|file| {
            let operation = plan.operations.iter().find(|operation| {
                file.to_ascii_lowercase().starts_with(&(operation.source_root.to_ascii_lowercase() + "/"))
            })?;
            let relative = &file[operation.source_root.len() + 1..];
            return Some(operation.target_root.join(relative));
        })
        .collect();
    let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
    assert_eq!(destinations.len(), copies.len(), "both copies are planned: {sources:?}");
    let [first, second, ..] = destinations.as_slice() else {
        panic!("expected two planned copies: {sources:?}");
    };
    assert_eq!(first, second, "the HD texture replaces the main one: {sources:?}");
    let main = sources.iter().position(|source| source.starts_with("Pack/Main"));
    let option = sources.iter().position(|source| source.starts_with("Pack/Optional"));
    assert!(main < option, "the option copies after the tree it replaces files of: {sources:?}");
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_readme_beside_folders_split_apart_is_not_installed()
{
    // A package root holding CLEO/, data/ and modloader/ is split into the
    // folders each placement needs. Its readme was split out with them and
    // installed into the package's ModLoader folder as if it were payload.
    let root = test_root("readme_split_child");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("Split.zip");
    write_zip_package(
        &package,
        &[
            ("Pack/CLEO/a.cs", "a"),
            ("Pack/data/c.dat", "c"),
            ("Pack/modloader/PackML/b.dff", "b"),
            (
                "Pack/readme.txt",
                "How to install:\n1. Copy the CLEO folder to your GTA SA directory.\n2. Copy the modloader folder to your GTA SA directory.",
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
    let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
    assert!(
        !sources.iter().any(|source| source.to_ascii_lowercase().ends_with("readme.txt")),
        "the readme is not installed: {sources:?}"
    );
    assert!(sources.contains(&"Pack/data"), "the payload folders still install: {sources:?}");
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_readme_that_says_replace_or_overwrite_places_the_file()
{
    // "Copy handling.dat to your GTA IV\common\data folder" installed the
    // file; "Replace handling.dat in your GTA IV\common\data folder" and
    // "Overwrite carcols.dat in GTAIV/common/data" were not read as
    // instructions at all, and on GTA IV, with no ModLoader to find a
    // loose data file by name, the mod installed nothing.
    let root = test_root("replace_verbs");
    fs::write(root.join("GTAIV.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let cases = [
        ("replace.zip", "handling.dat", "Replace handling.dat in your GTA IV\\common\\data folder.\n"),
        ("overwrite.zip", "carcols.dat", "Overwrite carcols.dat in GTAIV/common/data with this file.\n"),
    ];
    for (name, file, readme) in cases
    {
        let package = root.join(name);
        write_zip_package(&package, &[(file, "data"), ("readme.txt", readme)]);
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
        let placements: Vec<(String, PathBuf)> = plan
            .operations
            .iter()
            .map(|operation| (operation.source_root.clone(), operation.target_root.clone()))
            .collect();
        assert_eq!(placements, vec![(file.to_string(), root.join("common").join("data"))], "{readme}");
    }
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_readme_naming_one_loader_data_file_keeps_the_rest_of_the_mod_folder()
{
    // "Copy handling.cfg to your GTA SA data folder" in a handling mod
    // that also ships vehicles.ide narrowed the install to handling.cfg
    // alone: vehicles.ide was dropped from the plan, though ModLoader
    // reads both by name from the mod folder the layout already chose.
    let root = test_root("named_loader_data_file");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let cases = [
        ("copy.zip", "Copy handling.cfg to your GTA SA data folder.\n"),
        ("replace.zip", "Replace handling.cfg in your GTA SA data folder with the one included.\n"),
    ];
    for (name, readme) in cases
    {
        let package = root.join(name);
        write_zip_package(
            &package,
            &[
                ("Realistic Handling/handling.cfg", "; handling"),
                ("Realistic Handling/vehicles.ide", "cars"),
                ("Realistic Handling/readme.txt", readme),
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
        let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
        let loader = root.join("modloader");
        let in_loader = plan.operations.iter().all(|operation| operation.target_root.starts_with(&loader));

        assert_eq!(sources, vec!["Realistic Handling"], "{readme}");
        assert!(in_loader, "{readme}");
    }
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_stale_readme_naming_an_absent_folder_is_not_applied()
{
    let root = test_root("stale_readme_folder");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("ehi.zip");
    write_zip_package(
        &package,
        &[
            (
                "Readme.txt",
                "Installation:\nExtract the folder \"EHI\" to your Modloader folder.\n",
            ),
            (
                "Readme (original).txt",
                "Installation:\nDrag all files from the \"GTA San Andreas\" folder to the root game folder.\n",
            ),
            ("EHI/CLEO/script.cs", "script"),
            ("EHI/map.dff", "model"),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let stale = report
        .readme_instructions
        .iter()
        .find(|instruction| instruction.text.to_ascii_lowercase().contains("drag all files"))
        .expect("the stale sentence is recorded");
    assert!(
        stale.source.is_none() && stale.target.is_none(),
        "a folder from an older version is not borrowed from this package"
    );
    assert!(
        stale.confidence < crate::settings::readme_auto_confidence(),
        "the stale sentence is not auto-applied: {}",
        stale.confidence
    );
    let primary = report
        .readme_instructions
        .iter()
        .find(|instruction| instruction.text.to_ascii_lowercase().contains("extract the folder"))
        .expect("the current sentence is parsed");
    assert_eq!(primary.target.as_deref(), Some("modloader"));
    assert!(
        primary
            .source
            .as_deref()
            .is_some_and(|source| source.ends_with("EHI")),
        "the folder this package actually contains is the source: {:?}",
        primary.source
    );
    let options = CommandOptions {
        game_root: root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let plan = build_install_plan(&report, &options);
    assert!(
        plan.operations.iter().any(|operation| {
            operation.source_root.ends_with("EHI")
                && operation.target_root.starts_with(root.join("modloader"))
        }),
        "the author's ModLoader placement stands: {:?}",
        plan.operations
            .iter()
            .map(|operation| (&operation.source_root, &operation.target_root))
            .collect::<Vec<_>>()
    );
    assert!(
        plan.operations
            .iter()
            .all(|operation| !operation.source_root.ends_with("EHI")
                || operation.target_root != root),
        "the stale root placement is not applied"
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}
