//! Requirement instructions: loaders are named, advice and credit lines are not dependencies.

use crate::prelude::{PathBuf, ReadmeAction, analyze_package, env, fs, unix_now};
use super::*;

#[test]
fn a_loader_named_without_a_space_is_named()
{
    let root: PathBuf = env::temp_dir().join(format!(
        "sa-mod-manager-loader-name-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create fixture");
    fs::write(root.join("GTAV.exe"), b"exe").expect("write fixture");
    let package = root.join("loader.zip");
    write_zip_package(
        &package,
        &[
            (
                "readme.txt",
                "Drop Example.asi to your game folder (you need to have Scripthook and AsiLoader installed).
",
            ),
            ("Example.asi", "x"),
        ],
    );
    let report = analyze_package(&package, &root).expect("analyze package");
    let targets: Vec<&str> = report
        .readme_instructions
        .iter()
        .filter(|instruction| instruction.action == ReadmeAction::Requires)
        .filter_map(|instruction| instruction.target.as_deref())
        .collect();
    assert!(
        targets.contains(&"ASI Loader"),
        "the loader is named: {targets:?}"
    );
    crate::test_support::remove_fixture_tree(&root);
}

#[test]
fn advice_lines_do_not_become_dependency_instructions()
{
    let root: PathBuf = env::temp_dir().join(format!(
        "sa-mod-manager-advice-line-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create fixture");
    fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
    let package = root.join("advice.zip");
    write_zip_package(
        &package,
        &[
            (
                "readme.txt",
                "In the case you want to update settings from the XML file, you will need to press the key assigned to the \"ReloadSettings\" option.\nsettings_menu.ini should contain all info you need.\nYou need OpenIV to install these files.\n",
            ),
            ("payload/data.dat", "x"),
        ],
    );
    let report = analyze_package(&package, &root).expect("analyze package");
    let texts: Vec<&str> = report
        .readme_instructions
        .iter()
        .map(|instruction| instruction.text.as_str())
        .collect();
    assert!(
        report.readme_instructions.iter().any(|instruction| {
            instruction.action == ReadmeAction::Requires
                && instruction.text.contains("OpenIV")
        }),
        "the real requirement is kept: {texts:?}"
    );
    assert!(
        !texts
            .iter()
            .any(|text| text.contains("press the key") || text.contains("should contain")),
        "usage advice is not a dependency: {texts:?}"
    );
    crate::test_support::remove_fixture_tree(&root);
}

#[test]
fn a_credit_line_is_not_a_dependency_instruction()
{
    let root: PathBuf = env::temp_dir().join(format!(
        "sa-mod-manager-credit-line-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create fixture");
    fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
    let package = root.join("credit.zip");
    write_zip_package(
        &package,
        &[
            (
                "readme.txt",
                "Model from: Forza 4, Forza Horizon 2, Need for Speed Rivals\nYou need OpenIV to install these files.\n",
            ),
            ("payload/data.dat", "x"),
        ],
    );
    let report = analyze_package(&package, &root).expect("analyze package");
    let texts: Vec<&str> = report
        .readme_instructions
        .iter()
        .map(|instruction| instruction.text.as_str())
        .collect();
    assert!(
        report.readme_instructions.iter().any(|instruction| {
            instruction.action == ReadmeAction::Requires
                && instruction.text.contains("OpenIV")
        }),
        "the real requirement is kept: {texts:?}"
    );
    assert!(
        !texts
            .iter()
            .any(|text| text.contains("Model from") || text.contains("Need for Speed")),
        "an asset credit is not a dependency: {texts:?}"
    );
    crate::test_support::remove_fixture_tree(&root);
}
