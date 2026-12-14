//! Tests for a plugin's config following the plugin it belongs to.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn a_readme_naming_only_the_plugin_keeps_its_own_config_beside_it()
{
    // "Copy SilentPatchSA.asi to your game directory" narrowed the planned
    // `SilentPatch` root to the .asi, and the plugin's own SilentPatchSA.ini
    // (its settings, which the analyzer keeps with the plugin) was dropped.
    let root = test_root("readme_plugin_only");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("SilentPatch.zip");
    let payload = [
        ("SilentPatch/SilentPatchSA.asi", "asi"),
        ("SilentPatch/SilentPatchSA.ini", "[SilentPatch]"),
    ];
    let mut entries = payload.to_vec();
    entries.push(("SilentPatch/ReadMe.txt", "Copy SilentPatchSA.asi to your game directory."));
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
    assert_eq!(files, payload.len(), "the .ini follows its .asi: {sources:?}");
    assert!(
        plan.operations.iter().all(|operation| operation.target_root == root),
        "both go to the game folder"
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_plugin_config_does_not_leave_a_documentation_root_behind()
{
    // The plugin's .ini sat in `MyAsi/scripts/` beside its .asi, but was
    // also classified into a coarse `MyAsi` ModLoader candidate. Splitting
    // that root around `MyAsi/scripts` left only the readme, which then
    // installed into `modloader/100_<pkg>/` as if it were a mod.
    let root = test_root("plugin_config_doc_root");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("MyAsi.zip");
    write_zip_package(
        &package,
        &[
            ("MyAsi/scripts/MyAsi.asi", "asi"),
            ("MyAsi/scripts/MyAsi.ini", "[MyAsi]"),
            ("MyAsi/notes.txt", "release notes"),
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
    assert_eq!(sources, vec!["MyAsi/scripts"], "only the plugin folder installs");
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_config_beside_its_plugin_follows_it()
{
    let root = test_root("plugin_config_sibling");
    fs::write(root.join("GTAIV.exe"), b"exe")
        .fixture("the test fixture is created before this assertion reads it");
    let package = root.join("zlp.zip");
    write_zip_package(
        &package,
        &[
            ("ZolikaPatch.asi", "plugin"),
            ("ZolikaPatch.ini", "[Options]"),
            ("ZolikaPatch.toml", "Option = true"),
            ("unrelated.ini", "[Other]"),
        ],
    );
    let report = analyze_package(&package, &root)
        .fixture("the test fixture is created before this assertion reads it");
    for config in a_config_beside_its_plugin_follows_it_cases()
    {
        assert!(
            report
                .install_candidates
                .iter()
                .any(|candidate| candidate
                    .file_paths
                    .iter()
                    .any(|path| path == config)),
            "{config} is part of the plan"
        );
        assert!(
            !report
                .manual_payloads
                .iter()
                .any(|payload| payload.path == config),
            "{config} is not a manual step"
        );
    }
    remove_directory_if_exists(&root)
        .fixture("the test fixture is created before this assertion reads it");
}

/// Cases for `a_config_beside_its_plugin_follows_it`, declared apart from the logic that reads them.
pub(in crate::planning::analysis::tests) fn a_config_beside_its_plugin_follows_it_cases() -> Vec<&'static str>
{
    return vec!["ZolikaPatch.ini", "ZolikaPatch.toml"];
}

#[test]
fn a_config_follows_a_script_with_an_author_suffix()
{
    let root = test_root("script_config_prefix");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("cleo.zip");
    write_zip_package(
        &package,
        &[
            ("Interface/cleo/Enhance ParticleTXD (Junior_Djjr).cs", "script"),
            ("Interface/cleo/Enhance ParticleTXD.ini", "[Options]"),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    assert!(
        report.install_candidates.iter().any(|candidate| candidate
            .file_paths
            .iter()
            .any(|path| path.ends_with("Enhance ParticleTXD.ini"))),
        "the script config is part of the plan"
    );
    assert!(
        !report
            .manual_payloads
            .iter()
            .any(|payload| payload.path.ends_with("Enhance ParticleTXD.ini")),
        "the script config is not a manual step"
    );
    remove_directory_if_exists(&root)
        .expect("the test fixture is created before this assertion reads it");
}
