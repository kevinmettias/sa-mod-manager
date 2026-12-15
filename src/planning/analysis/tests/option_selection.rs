//! Tests for plans built from a package's options: selected, unselected and split-off option folders.

use crate::prelude::FixtureValue;
use crate::prelude::*;
use super::*;

#[test]
fn a_package_root_payload_leaves_an_unselected_option_out()
{
    // A payload rooted at the package itself (`.`) never counted any
    // option as inside it, so one operation copied the whole tree: the
    // plan listed `Extras` as skipped and installed it anyway.
    let root = test_root("root_payload_option");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let package = root.join("cars.zip");
    write_zip_package(
        &package,
        &[
            ("data/handling.cfg", "base"),
            ("models/car.dff", "model"),
            ("Extras/data/handling.cfg", "extra"),
        ],
    );
    let report = analyze_package(&package, &root).fixture("analyze");
    assert!(
        report.option_groups.iter().any(|group| group == "Extras"),
        "options: {:?}",
        report.option_groups
    );

    let plan = plan_without_includes(&report, &root);

    let planned: usize = plan.operations.iter().map(|operation| operation.file_count).sum();
    assert_eq!(planned, SAMPLE_TWO_02, "{:#?}", describe_plan(&plan));
    let data = plan
        .operations
        .iter()
        .find(|operation| operation.source_root.eq_ignore_ascii_case("data"))
        // a panic here is the test's failure signal, and a failed assertion has no caller to recover
        .unwrap_or_else(|| panic!("data is its own root: {:#?}", describe_plan(&plan)));
    assert!(
        data.target_root.ends_with("data"),
        "data keeps its folder: {}",
        data.target_root.display()
    );
    remove_directory_if_exists(&root).fixture("remove fixture");
}

#[test]
fn a_split_payload_with_an_option_inside_still_installs_its_main_files()
{
    // MyMod/ holds a CLEO script and its text (two target kinds, so it is
    // installed file by file) beside an Optional/ folder. Holding an option
    // made the whole source count as optional, and every file of it,
    // the main script included, was skipped.
    let root = test_root("split_with_option");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let package = root.join("mymod.zip");
    write_zip_package(
        &package,
        &[
            ("MyMod/MyMod.cs", "script"),
            ("MyMod/MyMod.fxt", "text"),
            ("MyMod/Optional/extra.cs", "extra"),
        ],
    );
    let report = analyze_package(&package, &root).fixture("analyze");
    let installs = |plan: &InstallPlan, path: &str| {
        return plan
            .operations
            .iter()
            .any(|operation| operation.source_root.eq_ignore_ascii_case(path));
    };
    let installs_option = |plan: &InstallPlan| {
        return plan.operations.iter().any(|operation| {
            operation
                .source_root
                .to_ascii_lowercase()
                .starts_with("mymod/optional")
        });
    };

    let plan = plan_without_includes(&report, &root);

    assert!(installs(&plan, "MyMod/MyMod.cs"), "{:#?}", describe_plan(&plan));
    assert!(!installs_option(&plan), "{:#?}", describe_plan(&plan));
    let options = CommandOptions {
        game_root: root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::from(["MyMod/Optional".to_string()]),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let selected = build_install_plan(&report, &options);
    assert!(installs_option(&selected), "{:#?}", describe_plan(&selected));
    assert!(installs(&selected, "MyMod/MyMod.cs"), "{:#?}", describe_plan(&selected));
    remove_directory_if_exists(&root).fixture("remove fixture");
}

#[test]
fn choosing_a_texture_variant_keeps_the_files_every_variant_shares()
{
    // HD/SD texture folders beside the car's model and data: choosing HD
    // installed only the HD folder and silently dropped car.dff and
    // vehicles.ide, which every variant needs.
    let root = test_root("variant_shared_files");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let package = root.join("mycar.zip");
    write_zip_package(
        &package,
        &[
            ("MyCar/models/car.dff", "model"),
            ("MyCar/data/vehicles.ide", "ide"),
            ("MyCar/textures/HD/car.txd", "hd"),
            ("MyCar/textures/SD/car.txd", "sd"),
        ],
    );
    let report = analyze_package(&package, &root).fixture("analyze");
    assert!(
        report.option_groups.iter().any(|group| group == "MyCar/textures/HD"),
        "options: {:?}",
        report.option_groups
    );
    let mut options = CommandOptions {
        game_root: root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    options.includes.insert("MyCar/textures/HD".to_string());

    let plan = build_install_plan(&report, &options);

    let sources: Vec<String> = plan
        .operations
        .iter()
        .map(|operation| operation.source_root.to_ascii_lowercase())
        .collect();
    let planned: usize = plan.operations.iter().map(|operation| operation.file_count).sum();
    assert_eq!(planned, SAMPLE_THREE_02, "{:#?}", describe_plan(&plan));
    assert!(sources.iter().any(|source| source == "mycar/textures/hd"), "{sources:?}");
    assert!(!sources.iter().any(|source| source.contains("/sd")), "{sources:?}");
    remove_directory_if_exists(&root).fixture("remove fixture");
}

#[test]
fn a_folder_split_off_around_an_option_keeps_its_own_folder()
{
    // With an option beside it, a payload is split into its children, and
    // every child folder was sent to the payload's own target: the files
    // of `MyScript/MyScript/` landed directly in CLEO, not in CLEO/MyScript.
    let root = test_root("split_child_folder");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let package = root.join("myscript.zip");
    write_zip_package(
        &package,
        &[
            ("MyScript/MyScript.cs", "script"),
            ("MyScript/MyScript/data.dat", "data"),
            ("MyScript/Settings/hard.ini", "[x]"),
        ],
    );
    let report = analyze_package(&package, &root).fixture("analyze");

    let plan = plan_without_includes(&report, &root);

    let child = plan
        .operations
        .iter()
        .find(|operation| operation.source_root.eq_ignore_ascii_case("MyScript/MyScript"))
        // a panic here is the test's failure signal, and a failed assertion has no caller to recover
        .unwrap_or_else(|| panic!("the child folder is a root: {:#?} {:?}", describe_plan(&plan), report.option_groups));
    let script = plan
        .operations
        .iter()
        .find(|operation| operation.source_root.eq_ignore_ascii_case("MyScript/MyScript.cs"))
        // a panic here is the test's failure signal, and a failed assertion has no caller to recover
        .unwrap_or_else(|| panic!("the script is a root: {:#?}", describe_plan(&plan)));
    assert_eq!(child.target_root, script.target_root.join("MyScript"));
    remove_directory_if_exists(&root).fixture("remove fixture");
}

#[test]
fn a_folder_routed_on_its_own_is_not_also_copied_by_the_package_root()
{
    // A car pack with loose models and a CLEO spawner: the models make
    // the package root (`.`) a ModLoader root, and CLEO/ is routed to the
    // game's CLEO folder. The root copied its whole tree, CLEO/ included,
    // so the spawner was deployed twice and ran twice: once by CLEO and
    // once by ModLoader's CLEO support from the mod's folder.
    let root = test_root("root_payload_routed_child");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let package = root.join("carpack.zip");
    write_zip_package(
        &package,
        &[
            ("CLEO/spawner.cs", "script"),
            ("models/car.dff", "model"),
            ("models/car.txd", "texture"),
        ],
    );
    let report = analyze_package(&package, &root).fixture("analyze");

    let plan = plan_without_includes(&report, &root);

    let planned: usize = plan.operations.iter().map(|operation| operation.file_count).sum();
    // literal: allow: the fixture value is the specimen under judgment
    assert_eq!(planned, 3, "each file is placed once: {:#?}", describe_plan(&plan));
    let cleo: Vec<&InstallOperation> = plan
        .operations
        .iter()
        .filter(|operation| {
            let source = normalize_path(&operation.source_root).to_ascii_lowercase();
            return source == "." || source == "cleo";
        })
        .collect();
    assert_eq!(cleo.len(), 1, "one root places the spawner: {:#?}", describe_plan(&plan));
    let spawner = cleo.first().expect("one root places the spawner");
    assert!(
        spawner.target_root.ends_with("CLEO"),
        "and it is the CLEO root: {}",
        spawner.target_root.display()
    );
    let models = plan
        .operations
        .iter()
        .find(|operation| operation.source_root.eq_ignore_ascii_case("models"))
        // a panic here is the test's failure signal, and a failed assertion has no caller to recover
        .unwrap_or_else(|| panic!("models is its own root: {:#?}", describe_plan(&plan)));
    assert!(
        models.target_root.ends_with(Path::new("modloader").join("carpack").join("models"))
            || models.target_root.to_string_lossy().to_ascii_lowercase().replace('\\', "/").ends_with("carpack/models"),
        "the models keep their place in the mod's folder: {}",
        models.target_root.display()
    );
    remove_directory_if_exists(&root).fixture("remove fixture");
}

#[test]
fn a_loader_folder_beside_an_option_is_planned_like_without_one()
{
    // A package holding an option folder is split into its parts around
    // the option. A literal `modloader/` folder among them took the
    // place of a named mod folder (`modloader/<name>`), and working out
    // its destination indexed past the end of its path: the import
    // panicked.
    for wrapper in a_loader_folder_beside_an_option_is_planned_like_without_one_cases()
    {
        let root = test_root("loader_folder_beside_option");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("pack.zip");
        let files = [
            format!("{wrapper}modloader/MyMod/z.dff"),
            format!("{wrapper}data/handling.cfg"),
            format!("{wrapper}Optional/CLEO/b.cs"),
        ];
        let entries: Vec<(&str, &str)> = files.iter().map(|file| (file.as_str(), "content")).collect();
        write_zip_package(&package, &entries);
        let report = analyze_package(&package, &root).fixture("analyze");

        let plan = plan_without_includes(&report, &root);

        let loader = plan
            .operations
            .iter()
            .find(|operation| normalize_path(&operation.source_root).ends_with("modloader/MyMod"))
            // a panic here is the test's failure signal, and a failed assertion has no caller to recover
            .unwrap_or_else(|| panic!("the named mod folder is its own root: {:#?}", describe_plan(&plan)));
        assert!(
            loader.target_root.ends_with(Path::new("modloader").join("100_pack")),
            "it installs into the package's loader folder, as without an option: {}",
            loader.target_root.display()
        );
        remove_directory_if_exists(&root).fixture("remove fixture");
    }
}

/// Cases for `a_loader_folder_beside_an_option_is_planned_like_without_one`, declared apart from the logic that reads them.
pub(super) fn a_loader_folder_beside_an_option_is_planned_like_without_one_cases() -> Vec<&'static str>
{
    return vec!["", "Wrapper/"];
}

#[test]
fn a_selected_option_with_its_own_candidate_is_planned_once()
{
    // An ASI mod in a wrapper folder with an Extras/ option of models:
    // the wrapper is the ASI payload (game root) and holds the option, so
    // the payload is split around it. The selected option went in as a
    // part of the payload, at the payload's target, while its own
    // candidate planned it into the mod's ModLoader folder: the models
    // were deployed twice, once loose in the game's own models/ folder.
    let root = test_root("option_with_own_candidate");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let package = root.join("pack.zip");
    write_zip_package(
        &package,
        &[
            ("Wrapper/x.asi", "plugin"),
            ("Wrapper/Extras/models/e.dff", "model"),
        ],
    );
    let report = analyze_package(&package, &root).fixture("analyze");
    let options = CommandOptions {
        game_root: root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::from(["Wrapper/Extras".to_string()]),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };

    let plan = build_install_plan(&report, &options);

    let extras: Vec<&InstallOperation> = plan
        .operations
        .iter()
        .filter(|operation| normalize_path(&operation.source_root).eq_ignore_ascii_case("Wrapper/Extras"))
        .collect();
    assert_eq!(extras.len(), 1, "the option is planned once: {:#?}", describe_plan(&plan));
    let option = extras.first().expect("the option is planned");
    assert!(
        option.target_root.ends_with(Path::new("modloader").join("100_pack")),
        "by its own candidate: {}",
        option.target_root.display()
    );
    remove_directory_if_exists(&root).fixture("remove fixture");
}
