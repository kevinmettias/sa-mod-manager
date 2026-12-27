//! Tests for readme lines that name several folders or files in one sentence.

use super::*;

#[test]
fn a_multi_folder_drag_and_drop_line_expands_to_one_root_per_folder()
{
    let root = test_root("multi_folder_drag_drop");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("hd.zip");
    write_zip_package(
        &package,
        &[
            (
                "Readme.txt",
                "Drag and drop \"models,anim,data\" folders into your GTA SA directory.
",
            ),
            ("models/ped.dff", "model"),
            ("anim/ped.ifp", "anim"),
            ("data/ped.dat", "data"),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let drag: Vec<_> = report
        .readme_instructions
        .iter()
        .filter(|instruction| instruction.text.to_ascii_lowercase().contains("drag and drop"))
        .collect();
    assert_eq!(drag.len(), SAMPLE_THREE, "one instruction per named folder");
    let pairs: Vec<(Option<&str>, Option<&str>)> = drag
        .iter()
        .map(|instruction| (instruction.source.as_deref(), instruction.target.as_deref()))
        .collect();
    for folder in a_multi_folder_drag_and_drop_line_expands_to_one_root_per_folder_cases()
    {
        assert!(
            pairs.contains(&(Some(folder), Some(folder))),
            "{folder} keeps its own name under the game root: {pairs:?}"
        );
    }
    for instruction in &drag
    {
        assert!(
            instruction.confidence >= crate::settings::readme_auto_confidence(),
            "a resolved folder is applied: {}",
            instruction.confidence
        );
    }
    let options = CommandOptions {
        game_root: root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let plan = build_install_plan(&report, &options);
    // GTA SA: asset folders live in the package's ModLoader tree.
    let loader = root
        .join("modloader")
        .join(crate::settings::modloader_folder_name(&plan.package_id));
    for folder in a_multi_folder_drag_and_drop_line_expands_to_one_root_per_folder_cases_2()
    {
        assert!(
            plan.operations
                .iter()
                .any(|operation| operation.source_root == folder
                    && operation.target_root == loader.join(folder)),
            "{folder} installs under its own name in the loader tree: {:?}",
            plan.operations
                .iter()
                .map(|operation| (&operation.source_root, &operation.target_root))
                .collect::<Vec<_>>()
        );
    }
    assert!(
        plan.operations
            .iter()
            .all(|operation| operation.target_root != root.join("data")
                || operation.source_root == "data"),
        "models is never sent into data"
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

/// Cases for `a_multi_folder_drag_and_drop_line_expands_to_one_root_per_folder`, declared apart from the logic that reads them.
pub(in crate::planning::analysis::tests) fn a_multi_folder_drag_and_drop_line_expands_to_one_root_per_folder_cases() -> Vec<&'static str>
{
    return vec!["models", "anim", "data"];
}

/// Cases for `a_multi_folder_drag_and_drop_line_expands_to_one_root_per_folder`, declared apart from the logic that reads them.
pub(in crate::planning::analysis::tests) fn a_multi_folder_drag_and_drop_line_expands_to_one_root_per_folder_cases_2() -> Vec<&'static str>
{
    return vec!["models", "anim", "data"];
}

#[test]
fn a_multi_folder_line_with_a_missing_folder_stays_for_review()
{
    let root = test_root("multi_folder_missing");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("hd.zip");
    write_zip_package(
        &package,
        &[
            (
                "Readme.txt",
                "Drag and drop \"models,anim,data\" folders into your GTA SA directory.
",
            ),
            ("models/ped.dff", "model"),
            ("data/ped.dat", "data"),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let drag = report
        .readme_instructions
        .iter()
        .find(|instruction| instruction.text.to_ascii_lowercase().contains("drag and drop"))
        .expect("the sentence is recorded for review");
    assert!(
        drag.source.is_none() && drag.target.is_none(),
        "a partial list is not applied as a guess"
    );
    assert!(
        drag.confidence < crate::settings::readme_auto_confidence(),
        "the line is not auto-applied: {}",
        drag.confidence
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_readme_listing_two_files_inside_a_folder_installs_both()
{
    // "Copy SilentPatchSA.asi and SilentPatchSA.ini to your game
    // directory" names two files inside `SilentPatch/`. Only top-level
    // files counted as named, so the line parsed as a copy of the .asi
    // alone and narrowed the planned root to it: the plugin's own .ini
    // was never installed.
    let root = test_root("readme_one_file_of_root");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("SilentPatch.zip");
    let payload = [
        ("SilentPatch/SilentPatchSA.asi", "asi"),
        ("SilentPatch/SilentPatchSA.ini", "[SilentPatch]"),
    ];
    let mut entries = payload.to_vec();
    entries.push(("SilentPatch/ReadMe.txt", "Copy SilentPatchSA.asi and SilentPatchSA.ini to your game directory."));
    write_zip_package(&package, &entries);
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
    let files: usize = plan.operations.iter().map(|operation| operation.file_count).sum();
    let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
    assert_eq!(files, payload.len(), "the .asi and its .ini both install: {sources:?}");
    assert!(
        plan.operations.iter().all(|operation| operation.target_root == root),
        "both go to the game folder"
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_step_naming_two_files_installs_both()
{
    // "Put bmyst.dff and bmyst.txd in gta3.img" and "Replace infernus.dff
    // and infernus.txd" name two files, but a step whose target the list
    // reader could not place fell back to one instruction for its first
    // file, and the plan narrowed the install to it: the model went in
    // without its texture.
    let root = test_root("step_naming_two_files");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let cases = [
        (
            "skin.zip",
            "Skin/readme.txt",
            "Put bmyst.dff and bmyst.txd in gta3.img using IMG Tool.\n",
            ["Skin/bmyst.dff", "Skin/bmyst.txd"],
        ),
        (
            "car.zip",
            "Infernus/readme.txt",
            "Installation:\n1. Open gta3.img with IMG Tool 2.0\n2. Replace infernus.dff and infernus.txd\n3. Rebuild the archive\n",
            ["Infernus/infernus.dff", "Infernus/infernus.txd"],
        ),
    ];
    for (name, readme_path, readme, files) in cases
    {
        let package = root.join(name);
        write_zip_package(&package, &[(readme_path, readme), (files[0], "d"), (files[1], "t")]);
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
        let mut sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
        sources.sort_unstable();

        assert_eq!(sources, files.to_vec(), "{name}: both files install");
    }
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}
