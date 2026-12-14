//! Tests for roots one game loads from: GTA IV and V `scripts/` and Saints Row `Mods/`, wrapped or not.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn gta_iv_scripts_folder_is_one_scripts_root()
{
    let root = test_root("gta_iv_scripts_root");
    fs::write(root.join("GTAIV.exe"), b"exe").expect("the test fixture is created before this assertion reads it");
    let package = root.join("script-mod.zip");
    write_zip_package(
        &package,
        &[
            ("scripts/MyScript.net.dll", "dll"),
            ("scripts/MyScript.ini", "config"),
        ],
    );

    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let scripts = report
        .install_candidates
        .iter()
        .find(|candidate| candidate.source_root == "scripts")
        .expect("scripts root");
    assert!(scripts.component_paths.contains(&Component::Scripts));
    // No conflicting root: scripts/ must not also be classified as ModLoader
    // content, which would copy the folder into plugins/.
    assert!(!report
        .install_candidates
        .iter()
        .any(|candidate| candidate.source_root == "."));
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_saints_row_file_directly_under_mods_lands_in_mods()
{
    // A loose file under a Saints Row `Mods/` tree took its own path as
    // its target, and a single-file root's target is the folder it goes
    // into, so it installed at `Mods/items.xtbl/items.xtbl`.
    let root = test_root("sr2_mods_file");
    fs::write(root.join("SR2_pc.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("items.zip");
    write_zip_package(&package, &[("Mods/items.xtbl", "<table/>")]);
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
    let operation = plan
        .operations
        .iter()
        .find(|operation| operation.source_root == "Mods/items.xtbl")
        .expect("the file installs");
    assert_eq!(operation.target_root, root.join("Mods"), "the folder it goes into");
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_wrapped_saints_row_mods_tree_still_lands_in_mods()
{
    // Archives often wrap their tree in a folder named after the release.
    // Only a top-level `Mods/` was recognised, so `<wrapper>/Mods/<mod>`
    // was classified as loose overrides and installed into the game
    // folder itself, where the Juiced patch never finds a mod.
    let root = test_root("sr2_wrapped_mods");
    fs::write(root.join("SR2_pc.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("wrapped.zip");
    write_zip_package(
        &package,
        &[
            ("SrWrap v1.2/Mods/WrapMod/items.xtbl", "<table/>"),
            ("SrWrap v1.2/Mods/WrapMod/weapons.xtbl", "<table/>"),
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
    let targets: Vec<(&str, &Path)> = plan
        .operations
        .iter()
        .map(|operation| (operation.source_root.as_str(), operation.target_root.as_path()))
        .collect();
    let expected = root.join("Mods").join("WrapMod");
    assert_eq!(
        targets,
        vec![("SrWrap v1.2/Mods/WrapMod", expected.as_path())],
        "the mod keeps its Mods/<mod> folder"
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_wrapped_gta_v_scripts_folder_still_lands_in_scripts()
{
    // Only a top-level `scripts/` was recognised. Wrapped in a folder
    // named after the release, the tree fell to the wrapper fallback, was
    // called ModLoader content (which GTA V does not have) and installed
    // as `<game>/Cool Script v2/`, where no script hook loads it.
    let root = test_root("gtav_wrapped_scripts");
    fs::write(root.join("GTA5.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("script.zip");
    let files = [
        ("Cool Script v2/scripts/CoolScript.dll", "dll"),
        ("Cool Script v2/scripts/CoolScript/data.xml", "<x/>"),
    ];
    write_zip_package(&package, &files);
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
    let targets: Vec<(&str, &Path, usize)> = plan
        .operations
        .iter()
        .map(|operation| {
            return (
                operation.source_root.as_str(),
                operation.target_root.as_path(),
                operation.file_count,
            );
        })
        .collect();
    let expected = root.join("scripts");
    assert_eq!(
        targets,
        vec![("Cool Script v2/scripts", expected.as_path(), files.len())],
        "the scripts land where the script hook loads them"
    );
    // A root always spelled `scripts` named none of a `Scripts/` folder's
    // files: the preview counted nothing, and a case-sensitive file system
    // would copy nothing.
    let capitalised = root.join("capitalised.zip");
    write_zip_package(&capitalised, &[("Scripts/CoolScript.dll", "dll")]);
    let report = analyze_package(&capitalised, &root)
        .expect("the test fixture is created before this assertion reads it");
    let plan = build_install_plan(&report, &options);
    let counts: Vec<(&str, usize)> = plan
        .operations
        .iter()
        .map(|operation| (operation.source_root.as_str(), operation.file_count))
        .collect();
    assert_eq!(counts, vec![("Scripts", 1)], "the root names the package's own folder");
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn saints_row_loose_overrides_are_plan_content()
{
    let root = test_root("sr3_loose_overrides");
    fs::write(root.join("SaintsRowTheThird.exe"), b"exe")
        .fixture("the test fixture is created before this assertion reads it");
    let package = root.join("nude.zip");
    write_zip_package(
        &package,
        &[
            ("Mod/customization.xtbl", "table"),
            (
                "Mod/options/Waxed/customize_player.asm_pc",
                "asm",
            ),
            (
                "Mod/options/Pubic/customize_player.asm_pc",
                "asm",
            ),
            ("Mod/Image.jpg", "image"),
        ],
    );
    let report = analyze_package(&package, &root)
        .fixture("the test fixture is created before this assertion reads it");
    assert!(
        report
            .install_candidates
            .iter()
            .any(|candidate| candidate.file_paths.iter().any(|path| path
                == "Mod/customization.xtbl")),
        "the loose override is plan content"
    );
    let options = &report.option_groups;
    assert!(
        options.iter().any(|group| group.ends_with("Waxed")),
        "options: {options:?}"
    );
    assert!(
        options.iter().any(|group| group.ends_with("Pubic")),
        "options: {options:?}"
    );
    assert!(
        report
            .manual_payloads
            .iter()
            .all(|payload| !payload.path.contains("customization.xtbl")
                && !payload.path.ends_with(".jpg")),
        "loose overrides and documentation are not manual steps"
    );
    remove_directory_if_exists(&root)
        .fixture("the test fixture is created before this assertion reads it");
}
