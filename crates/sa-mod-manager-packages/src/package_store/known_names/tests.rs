//! A misspelled field or operation refuses the package and names the right word.

use super::super::{
    MODULE_CONTRACT, PACKAGE_CONTRACT, PACKAGE_MANIFEST_NAME, PackageOutcome, PackageRoots,
    load_packages,
};
use super::*;
use crate::prelude::FixtureValue;
use crate::test_support::{remove_fixture_tree, test_fixture_root};

/// A later contract of the same major version than any manager of this line will have.
const LATER_CONTRACT: &str = "1.999";

/// Why a package with this one capability file did not load; empty when it did.
fn refusal(capability: &str, file: &str, text: &str) -> String
{
    return match outcome_of(&PACKAGE_CONTRACT.to_string(), capability, file, text)
    {
        PackageOutcome::Loaded(_) => String::new(),
        PackageOutcome::Rejected { reason } => reason,
        PackageOutcome::Skew { .. } => "contract skew".to_string(),
    };
}

/// How a package written against `contract` with this one capability file loads.
fn outcome_of(contract: &str, capability: &str, file: &str, text: &str) -> PackageOutcome
{
    let fixture = test_fixture_root("known-names");
    let bundled = fixture.join("bundled");
    let directory = bundled.join("sample");
    fs::create_dir_all(&directory).fixture("create the package");
    let manifest = format!(
        "id = \"sample\"\nversion = \"1.0.0\"\ncontract = \"{contract}\"\nadapter = \"sample\"\ndepends = []\ncapabilities = [\"{capability}\"]\n"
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
    let outcome = set.records().first().fixture("one package").outcome.clone();
    remove_fixture_tree(&fixture);
    return outcome;
}

#[test]
fn what_a_later_manager_added_is_left_out_of_a_package_made_for_it()
{
    let text = "later = true\n[[check]]\nlabel = \"Loader\"\npath = \"loader.asi\"\nlater = 1\n[[runtime]]\nname = \"hooks\"\nlibrary = \"hooks.asi\"\nfolder = \"hooks\"\nkind = \"asi\"\n[runtime.destinations]\nlater = \"Later\"\n";
    let same = refusal("infrastructure", "infrastructure.toml", text);
    for expected in ["field `later` is not known", "`later` in `check`", "`later` in `runtime.destinations`"]
    {
        assert!(same.contains(expected), "{same}");
    }
    let PackageOutcome::Loaded(package) = outcome_of(LATER_CONTRACT, "infrastructure", "infrastructure.toml", text) else
    {
        panic!("a package for a later manager loads without what that one added");
    };
    assert!(package.is_for_later_manager());
    let infrastructure = package.infrastructure.fixture("the file is read");
    assert_eq!(infrastructure.checks.len(), 1);
    assert_eq!(infrastructure.runtimes.len(), 1);
}

#[test]
fn a_package_for_a_later_manager_that_cannot_be_read_says_both_versions_and_why()
{
    let outcome = outcome_of(LATER_CONTRACT, "infrastructure", "infrastructure.toml", "[[check]]\nlabel = \"Loader\"\n");
    let refusal = outcome.refusal().fixture("a check needs its path");
    assert!(matches!(outcome, PackageOutcome::Skew { .. }), "{refusal}");
    for expected in [LATER_CONTRACT, &PACKAGE_CONTRACT.to_string(), "`path`"]
    {
        assert!(refusal.contains(expected), "{refusal}");
    }
}

#[test]
fn a_file_read_later_says_when_the_manager_is_too_old_for_it()
{
    let record = |contract: &str| {
        return crate::package_store::PackageRecord {
            id: "sample".to_string(),
            source: crate::package_store::PackageSourceKind::Bundled,
            source_root: PathBuf::new(),
            directory: PathBuf::new(),
            outcome: outcome_of(contract, "infrastructure", "infrastructure.toml", "script_hooks = [\"hook.dll\"]\n"),
            shadows: Vec::new(),
        };
    };
    let problem = AppError::Usage("unknown field `later`".to_string());
    let same = record(&PACKAGE_CONTRACT.to_string()).file_problem(&problem).to_string();
    assert!(same.contains("package `sample`") && !same.contains("update the manager"), "{same}");
    let later = record(LATER_CONTRACT).file_problem(&problem).to_string();
    assert!(later.contains("unknown field `later`") && later.contains("update the manager"), "{later}");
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
        ("infrastructure", "infrastructure.toml", "[[runtime]]\nname = \"Hooks\"\nlibary = \"hooks.asi\"\n", "field `libary` in `runtime` `Hooks` is not known; did you mean `library`?"),
        ("infrastructure", "infrastructure.toml", "[[runtime]]\npriorities = { default = 20, limits = 40 }\n", "field `limits` in `runtime.priorities` is not known; did you mean `limit`?"),
        ("infrastructure", "infrastructure.toml", "[[runtime]]\n[runtime.profiles]\nsection_prefx = \"a\"\n", "field `section_prefx` in `runtime.profiles` is not known; did you mean `section_prefix`?"),
        ("infrastructure", "infrastructure.toml", "[[runtime]]\n[runtime.destinations]\nplugin = \"a\"\n", "field `plugin` in `runtime.destinations` is not known; did you mean `plugins`?"),
        ("infrastructure", "infrastructure.toml", "[[runtime]]\n[[runtime.generation]]\nid = \"old\"\nmarker = [\"a.dll\"]\n", "field `marker` in `runtime.generation` `old` is not known; did you mean `markers`?"),
        ("content-categories", "categories.toml", "[[viewer]]\nid = \"hooks\"\nbadge = []\n", "field `badge` in `viewer` `hooks` is not known; did you mean `badges`?"),
        ("content-categories", "categories.toml", "[[viewer]]\n[[viewer.section]]\ncolums = [\"target\"]\n", "field `colums` in `viewer.section` is not known; did you mean `columns`?"),
        ("content-categories", "categories.toml", "[[viewer]]\n[[viewer.section]]\ncolumns = [{ shows = \"target\" }]\n", "field `shows` in `viewer.section.columns` is not known; did you mean `show`?"),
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
    let later: Vec<&str> = set
        .records()
        .iter()
        .filter(|record| return matches!(&record.outcome, PackageOutcome::Loaded(package) if package.is_for_later_manager()))
        .map(|record| return record.id.as_str())
        .collect();
    assert!(later.is_empty(), "their unknown fields would be left out in silence: {later:?}");
    assert!(!set.records().is_empty());
}
