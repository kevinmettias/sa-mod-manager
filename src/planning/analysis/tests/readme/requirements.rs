//! Tests for requirement, runtime and incompatibility statements in readmes.

use super::*;

#[test]
fn requirement_lines_are_named_and_negations_are_ignored()
{
    assert!(super::super::super::has_negated_requirement(
        "no additional mod like a map loader is needed"
    ));
    assert!(!super::super::super::has_negated_requirement(
        "you need openiv to install these files"
    ));
    let root = test_root("requirement_negation");
    fs::write(root.join("GTAIV.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("readme.zip");
    write_zip_package(
        &package,
        &[
            (
                "readme.txt",
                "You need OpenIV to install these files.\nThe added props work like the default ones and no additional mod like a map loader is needed.\n",
            ),
            ("payload/data.dat", "x"),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let requires: Vec<&ReadmeInstruction> = report
        .readme_instructions
        .iter()
        .filter(|instruction| instruction.action == ReadmeAction::Requires)
        .collect();
    let named: Vec<(&str, Option<&str>)> = requires
        .iter()
        .map(|instruction| (instruction.text.as_str(), instruction.target.as_deref()))
        .collect();
    assert!(
        requires
            .iter()
            .any(|instruction| instruction.text.contains("OpenIV")
                && instruction.target.as_deref() == Some("OpenIV")),
        "the requirement names OpenIV: {named:?}"
    );
    assert!(
        !report
            .readme_instructions
            .iter()
            .any(|instruction| instruction.text.contains("no additional mod")),
        "a negated need is not an instruction"
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn an_incompatibility_list_becomes_readme_conflict_evidence()
{
    let root = test_root("incompatible_mods");
    fs::write(root.join("GTAIV.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("preset.zip");
    write_zip_package(
        &package,
        &[
            ("d3d9.dll", "dll"),
            (
                "Incompatible Mods.txt",
                "These mods are NOT compatible with this preset:\n-DXVK, DxWrapper\n-Latest FusionFix\n-Any other ENB preset\n",
            ),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let conflicts: Vec<&str> = report
        .readme_instructions
        .iter()
        .filter(|instruction| instruction.action == ReadmeAction::Conflict)
        .map(|instruction| instruction.text.as_str())
        .collect();
    assert!(
        conflicts.iter().any(|text| text.contains("NOT compatible")),
        "the heading is conflict evidence: {conflicts:?}"
    );
    assert!(
        conflicts.iter().any(|text| text.contains("DXVK")),
        "list items inherit the paragraph's incompatibility: {conflicts:?}"
    );
    assert!(
        conflicts.iter().any(|text| text.contains("FusionFix")),
        "every list item is evidence: {conflicts:?}"
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn an_inherited_conflict_quotes_the_rule_not_just_the_label()
{
    let root = test_root("inherited_conflict");
    fs::write(root.join("GTAIV.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("options.zip");
    write_zip_package(
        &package,
        &[(
            "readme.txt",
            "Options\n* Nude Mod\nRemoves the pixelation effects so you can see naughty bits. Client side only\n## WARNING Incompatible with German version!\n",
        )],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let conflicts: Vec<&str> = report
        .readme_instructions
        .iter()
        .filter(|instruction| instruction.action == ReadmeAction::Conflict)
        .map(|instruction| instruction.text.as_str())
        .collect();
    assert!(
        conflicts.iter().any(|text| text.contains("Nude Mod")
            && text.contains("Incompatible with German version")),
        "the inherited entry quotes the author's rule: {conflicts:?}"
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_step_installing_a_runtime_the_package_lacks_is_a_requirement()
{
    // "1. Install Ultimate ASI Loader into your game folder. 2. Copy
    // MyMod.asi into the scripts folder." The first step names no
    // package content, so the whole package became its source: the
    // plugin was planned where the loader goes, and that plan outranked
    // the second step, which places the plugin.
    let root = test_root("readme_runtime_step");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("MyMod.zip");
    write_zip_package(
        &package,
        &[
            ("Pack/MyMod.asi", "asi"),
            (
                "Pack/readme.txt",
                "1. Install Ultimate ASI Loader (dinput8.dll) into your game folder.\n2. Copy MyMod.asi into the scripts folder.\n",
            ),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    assert!(
        report.readme_instructions.iter().any(|instruction| {
            instruction.action == ReadmeAction::Requires && instruction.target.as_deref() == Some("ASI Loader")
        }),
        "the loader step is a requirement"
    );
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
    assert!(
        plan.operations.iter().any(|operation| operation.target_root == root.join("scripts")),
        "the plugin goes where its own step places it: {targets:?}"
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}
