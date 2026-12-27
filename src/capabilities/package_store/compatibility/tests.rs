//! Tests of the content rules a package may write, and of what it is told when
//! one cannot be read.

use super::super::{LoadedPackage, PackageOutcome, PackageRoots, PackageSet, load_packages};
use crate::prelude::*;
use crate::test_support::{StubGame, remove_fixture_tree, test_fixture_root};

/// Write a package with this `compatibility.toml`.
fn write(packages: &Path, id: &str, depends: &[&str], compatibility: &str)
{
    stub(id, &[("compatibility", compatibility)]).write_depending_on(packages, depends);
}

fn stub<'a>(id: &'a str, capabilities: &'a [(&'a str, &'a str)]) -> StubGame<'a>
{
    return StubGame {
        id,
        operations: &["propose_operations"],
        needle: "",
        accepted: "{}",
        refused: "{}",
        capabilities,
    };
}

fn load(packages: &Path) -> PackageSet
{
    let roots = PackageRoots {
        configured: Vec::new(),
        installed: packages.join("installed"),
        bundled: packages.to_path_buf(),
    };
    return load_packages(&roots).fixture("load the packages");
}

fn resolved(packages: &PackageSet, id: &str) -> LoadedPackage
{
    let Some(package) = packages.resolved(id) else
    {
        panic!("{id} did not load: {}", rejection(packages, id));
    };
    return package;
}

/// Why the package was not loaded.
fn rejection(packages: &PackageSet, id: &str) -> String
{
    let record = packages
        .records()
        .iter()
        .find(|record| return record.id == id)
        .fixture("the package has a record");
    return match &record.outcome
    {
        PackageOutcome::Loaded(_) => "loaded".to_string(),
        other => format!("{other:?}"),
    };
}

const PACKS: &str = "[addon_packs]\nofficial_folder = \"packs/extra\"\narchive = \"pack.crt\"\nlist_file = \"packs.txt\"\n";

#[test]
fn a_rule_that_cannot_be_read_says_what_to_write()
{
    let root = test_fixture_root("content-rule-errors");
    let cases = [
        ("scripts-switch", "[content]\nscripts_folder_root = true\n".to_string(), "`script_folders`"),
        ("mods-switch", "[content]\nmods_folder_mod_root = false\n".to_string(), "`mod_root_folders`"),
        ("add-on-switch", "[content]\nadd_on_delivery_support = true\n".to_string(), "`replace_only_hint`"),
        ("nested-folder", "[content]\nscript_folders = [\"game/hooks\"]\n".to_string(), "must be one folder name"),
        ("long-words", "[content]\ninstall_mode_words = [\"one two three\"]\n".to_string(), "one or two words"),
        ("no-message", PACKS.to_string(), "field `message` must be a string"),
        ("typo", format!("{PACKS}message = \"list {{pak}} in {{list_file}}\"\n"), "{pack}, {official_folder}"),
        (
            "refusal-text",
            "[[content.risk]]\nid = \"a\"\nnames = [\"a\"]\nmessage = \"m\"\nrefuse_import = \"yes\"\n".to_string(),
            "`refuse_import` must be a boolean",
        ),
    ];
    for (id, compatibility, _) in &cases
    {
        write(&root, id, &[], compatibility);
    }
    let packages = load(&root);
    for (id, _, expected) in &cases
    {
        let reason = rejection(&packages, id);
        assert!(reason.contains(expected), "{id}: {reason}");
    }
    remove_fixture_tree(&root);
}

#[test]
fn a_pack_message_is_filled_in_with_the_declared_names()
{
    let root = test_fixture_root("pack-message");
    write(
        &root,
        "crate-game",
        &[],
        &format!("{PACKS}message = \"{{pack}}/{{archive}} under {{official_folder}}, named in {{list_file}}\"\n"),
    );
    let package = resolved(&load(&root), "crate-game");
    let packs = package
        .compatibility
        .and_then(|compatibility| return compatibility.addon_packs)
        .fixture("the pack layout");
    assert_eq!(packs.message_for("town"), "town/pack.crt under packs/extra, named in packs.txt");
    assert_eq!(
        packs.message_for("{archive}"),
        "{archive}/pack.crt under packs/extra, named in packs.txt",
        "a brace in the pack's own name is text"
    );
    remove_fixture_tree(&root);
}

#[test]
fn a_refusal_comes_with_the_rule_from_a_dependency()
{
    let root = test_fixture_root("refusal-from-dependency");
    let refusal = "[[content.risk]]\nid = \"crate-manifest\"\nnames = [\"crate.toml\"]\nmessage = \"apply it with Crate Tool\"\nrefuse_import = true\n";
    // A game and what it builds on may not answer the same plugin operation.
    StubGame { operations: &["diagnose"], ..stub("crate-tool", &[("compatibility", refusal)]) }.write_shared(&root);
    write(&root, "crate-game", &["crate-tool"], "[content]\nis_64_bit = true\n");
    let package = resolved(&load(&root), "crate-game");
    let rules = package.compatibility.fixture("the content rules").content.risk_rules;
    assert_eq!(rules.len(), 1);
    assert!(rules.iter().all(|rule| return rule.refuse_import));
    remove_fixture_tree(&root);
}
