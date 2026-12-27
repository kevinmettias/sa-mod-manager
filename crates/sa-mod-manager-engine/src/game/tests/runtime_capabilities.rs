//! A package written before runtimes listed `capabilities` keeps what its
//! runtimes' kinds gave it.

use crate::capabilities::package_store::{LoadedPackage, PackageOutcome, platform_packages};
use super::*;
use crate::prelude::FixtureValue;
use crate::test_support::{AddedPackages, StubGame, remove_fixture_tree, test_fixture_root};
use crate::workspace::{script_runtime_layout, folder_loader_layout};

/// The two runtimes as packages declared them before the field existed.
const BY_KIND: &str = r#"
[[runtime]]
name = "Folder loader"
asi = "loader.asi"
folder = "loader"
kind = "modloader"
config_file = "loader.ini"

[[runtime]]
name = "Script library"
asi = "scripts.asi"
folder = "scripts"
kind = "cleo"
plugins_folder = "script_plugins"
modules_folder = "script_modules"
"#;

fn game<'a>(id: &'a str, capabilities: &'a [(&'a str, &'a str)]) -> StubGame<'a>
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

fn resolved(id: &str) -> LoadedPackage
{
    let set = platform_packages().fixture("the loaded packages");
    let record = set.records().iter().find(|record| return record.id == id).fixture("the package");
    assert!(matches!(record.outcome, PackageOutcome::Loaded(_)), "{:?}", record.outcome);
    return set.resolved(id).fixture("the package resolves");
}

/// The capabilities of each runtime of the package, by runtime name.
fn capabilities(id: &str) -> BTreeMap<String, Vec<RuntimeCapability>>
{
    return resolved(id)
        .infrastructure
        .fixture("the package declares runtimes")
        .runtimes
        .into_iter()
        .map(|runtime| return (runtime.name, runtime.capabilities))
        .collect();
}

#[test]
fn a_runtime_without_the_field_keeps_what_its_kind_gave()
{
    let fixture = test_fixture_root("runtime-kind-implies");
    let packages = fixture.join("packages");
    let old = game("old-game", &[("infrastructure", BY_KIND)]);
    old.write(&packages);
    let root = fixture.join("old-game");
    old.install(&root);
    let loaded = AddedPackages::load(&packages);

    let layout = folder_loader_layout(&root).fixture("the loader's folder order is managed");
    assert_eq!(layout.name, "Folder loader");
    assert_eq!(layout.config_file, Some(root.join("loader").join("loader.ini")));
    assert!(script_runtime_layout(&root).is_some(), "the scripts are inventoried");
    drop(loaded);
    remove_fixture_tree(&fixture);
}

#[test]
fn only_an_absent_field_is_filled_in()
{
    let fixture = test_fixture_root("runtime-kind-listed");
    let packages = fixture.join("packages");
    let empty = BY_KIND.replace("asi =", "capabilities = []\nasi =");
    let own_kind = BY_KIND.replace("\"modloader\"", "\"crates\"").replace("\"cleo\"", "\"lua\"");
    // Another runtime of the package owns the mechanism already, and the
    // second one lacks the folders an inventory reads.
    let owned = "[[runtime]]\nname = \"Crates\"\nasi = \"crates.asi\"\nfolder = \"crates\"\nkind = \"crates\"\ncapabilities = [\"folder-priorities\"]\n\n\
        [[runtime]]\nname = \"Loader\"\nasi = \"loader.asi\"\nfolder = \"loader\"\nkind = \"modloader\"\n\n\
        [[runtime]]\nname = \"Scripts\"\nasi = \"scripts.asi\"\nfolder = \"scripts\"\nkind = \"cleo\"\n";
    game("empty-list", &[("infrastructure", empty.as_str())]).write(&packages);
    game("own-kind", &[("infrastructure", own_kind.as_str())]).write(&packages);
    game("owned-elsewhere", &[("infrastructure", owned)]).write(&packages);
    let loaded = AddedPackages::load(&packages);

    for id in ["empty-list", "own-kind"]
    {
        let found = capabilities(id);
        assert_eq!(found.len(), 2, "{id}: {found:?}");
        assert!(found.values().all(Vec::is_empty), "{id}: {found:?}");
    }
    let found = capabilities("owned-elsewhere");
    assert_eq!(found.get("Crates"), Some(&vec![RuntimeCapability::FolderPriorities]));
    assert_eq!(found.get("Loader"), Some(&Vec::new()));
    assert_eq!(found.get("Scripts"), Some(&Vec::new()));
    drop(loaded);
    remove_fixture_tree(&fixture);
}

#[test]
fn a_package_may_repeat_a_runtime_of_the_game_it_builds_on_without_the_field()
{
    let fixture = test_fixture_root("runtime-kind-repeated");
    let packages = fixture.join("packages");
    let listed = BY_KIND
        .replace("kind = \"modloader\"", "kind = \"modloader\"\ncapabilities = [\"folder-priorities\"]")
        .replace("kind = \"cleo\"", "kind = \"cleo\"\ncapabilities = [\"script-inventory\"]");
    game("base-game", &[("infrastructure", listed.as_str())]).write(&packages);
    let addition = StubGame {
        operations: &["resolve_conflicts"],
        ..game("built-on-it", &[("infrastructure", BY_KIND)])
    };
    addition.write_depending_on(&packages, &["base-game"]);
    let loaded = AddedPackages::load(&packages);

    assert_eq!(capabilities("built-on-it"), capabilities("base-game"));
    let runtimes = resolved("built-on-it").infrastructure.fixture("runtimes").runtimes;
    assert_eq!(runtimes.len(), 2, "the same runtime is not declared twice");
    drop(loaded);
    remove_fixture_tree(&fixture);
}
