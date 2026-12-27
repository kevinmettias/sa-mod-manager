//! A misspelled field or operation refuses the package and names the right word.

use super::super::{
    MODULE_CONTRACT, PACKAGE_CONTRACT, PACKAGE_MANIFEST_NAME, PackageOutcome, PackageRoots,
    load_packages,
};
use super::*;
use crate::prelude::FixtureValue;
use crate::test_support::{remove_fixture_tree, test_fixture_root};

/// Why a package with this one capability file did not load; empty when it did.
fn refusal(capability: &str, file: &str, text: &str) -> String
{
    let fixture = test_fixture_root("known-names");
    let bundled = fixture.join("bundled");
    let directory = bundled.join("sample");
    fs::create_dir_all(&directory).fixture("create the package");
    let manifest = format!(
        "id = \"sample\"\nversion = \"1.0.0\"\ncontract = \"{PACKAGE_CONTRACT}\"\nadapter = \"sample\"\ndepends = []\ncapabilities = [\"{capability}\"]\n"
    );
    fs::write(directory.join(PACKAGE_MANIFEST_NAME), manifest).fixture("write the manifest");
    fs::write(directory.join(file), text).fixture("write the capability file");
    fs::write(directory.join("plugin.wasm"), b"\0asm\x01\0\0\0").fixture("write a module");
    let set = load_packages(&PackageRoots {
        configured: Vec::new(),
        installed: fixture.join("installed"),
        bundled,
    })
    .fixture("load the packages");
    let record = set.records().first().fixture("one package");
    let reason = match &record.outcome
    {
        PackageOutcome::Loaded(_) => String::new(),
        PackageOutcome::Rejected { reason } => reason.clone(),
        PackageOutcome::Skew { .. } => "contract skew".to_string(),
    };
    remove_fixture_tree(&fixture);
    return reason;
}

#[test]
fn a_misspelled_field_refuses_the_package_and_names_the_right_one()
{
    let cases = [
        ("saves", "saves.toml", "[saves]\nsufixes = [\".sav\"]\n", "field `sufixes` in `saves` is not known; did you mean `suffixes`?"),
        ("saves", "saves.toml", "[saves]\n[[saves.variant]]\nvariant = \"one\"\nfolder = [[\"One\"]]\n", "field `folder` in `saves.variant` is not known; did you mean `folders`?"),
        ("placement", "placement.toml", "root_phrase = [\"game folder\"]\n[destinations]\nanything = \"Data\"\n", "field `root_phrase` is not known; did you mean `root_phrases`?"),
        ("infrastructure", "infrastructure.toml", "script_hook = [\"hook.dll\"]\n", "field `script_hook` is not known; did you mean `script_hooks`?"),
        ("infrastructure", "infrastructure.toml", "[[check]]\nlabel = \"Loader\"\npath = \"loader.asi\"\nseverity = \"error\"\n", "field `severity` in `check` is not known; use label, path, missing_severity"),
        ("infrastructure", "infrastructure.toml", "[loader]\nmarker = [\"dinput8.dll\"]\n", "field `marker` in `loader` is not known; did you mean `markers`?"),
        ("launch", "launch.toml", "[launch]\nwindowed = true\n", "field `windowed` in `launch` is not known; use strategy"),
        ("compatibility-rules", "compatibility-rules.json", "{\"rules\": [], \"rule\": []}", "unknown field `rule`"),
    ];
    for (capability, file, text, expected) in cases
    {
        let reason = refusal(capability, file, text);
        assert!(reason.contains(expected), "{file}: {reason}");
        assert!(reason.contains(file), "{reason}");
    }
}

#[test]
fn names_a_package_chooses_itself_are_not_fields()
{
    let placement = "[destinations]\nmy-tracks = \"Data/Tracks\"\n";
    assert_eq!(refusal("placement", "placement.toml", placement), "");
}

#[test]
fn an_operation_the_program_never_asks_for_refuses_the_package()
{
    let plugin = |operation: &str| {
        let text = format!(
            "[[plugin]]\nid = \"sample.plugin\"\nmodule = \"plugin.wasm\"\ncontract = \"{MODULE_CONTRACT}\"\noperations = [\"{operation}\"]\n"
        );
        return refusal("plugins", "plugins.toml", &text);
    };
    assert_eq!(plugin("resolve_launch"), "");
    let reason = plugin("resolve_lunch");
    assert!(reason.contains("`resolve_lunch`"), "{reason}");
    assert!(reason.contains("the nearest is `resolve_launch`"), "{reason}");
}

#[test]
fn every_bundled_package_has_only_known_fields()
{
    let set = load_packages(&PackageRoots {
        configured: Vec::new(),
        installed: PathBuf::from("no-such-folder"),
        bundled: crate::test_support::repository_root().join("packages"),
    })
    .fixture("load the bundled packages");
    let refused: Vec<(&str, &PackageOutcome)> = set
        .records()
        .iter()
        .filter(|record| return !matches!(record.outcome, PackageOutcome::Loaded(_)))
        .map(|record| return (record.id.as_str(), &record.outcome))
        .collect();
    assert!(refused.is_empty(), "{refused:?}");
    assert!(!set.records().is_empty());
}
