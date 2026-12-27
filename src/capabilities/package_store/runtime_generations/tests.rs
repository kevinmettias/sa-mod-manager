//! What a package author is told about a generation or a destination the
//! program cannot use.

use super::*;
use crate::capabilities::package_store::platform_packages;
use crate::prelude::FixtureValue;
use crate::test_support::{AddedPackages, StubGame, remove_fixture_tree, test_fixture_root};

fn runtime(text: &str) -> toml::Table
{
    return toml::from_str(text).fixture("a runtime table");
}

#[test]
fn generations_the_host_could_not_tell_apart_are_refused()
{
    let refused = |text: &str| return parse_generations(&runtime(text)).expect_err("the generations are refused");

    let twice = "[[generation]]\nid = \"old\"\nlabel = \"Old\"\n[[generation]]\nid = \"old\"\nlabel = \"Older\"\n";
    assert!(refused(twice).contains("declared more than once"));
    let two_fallbacks = "[[generation]]\nid = \"old\"\nlabel = \"Old\"\nlegacy = true\n\
        [[generation]]\nid = \"new\"\nlabel = \"New\"\nlegacy = true\n";
    let reason = refused(two_fallbacks);
    assert!(reason.contains("`old` and `new`"), "{reason}");
    assert!(refused("[[generation]]\nid = \"absent\"\nlabel = \"None\"\n").contains("must not be absent or present"));
    let misspelled = refused("[[generation]]\nid = \"old\"\nlabel = \"Old\"\nmarker = [\"a.dll\"]\n");
    assert!(misspelled.contains("generation `old`") && misspelled.contains("marker"), "{misspelled}");
    let without_extension = "[[generation]]\nid = \"new\"\nlabel = \"New\"\nbundled_plugin_prefix = \"nx.\"\n";
    assert!(refused(without_extension).contains("`plugin_extension`"));
}

#[test]
fn a_runtime_that_names_an_unknown_destination_does_not_load()
{
    let fixture = test_fixture_root("runtime-destinations");
    let packages = fixture.join("packages");
    let infrastructure = "[[runtime]]\nname = \"Lua host\"\nasi = \"lua.asi\"\nfolder = \"lua\"\nkind = \"lua\"\n\
        destinations = { plugins = \"lua-plugins\", text = \"lua-txet\" }\n\n\
        [[runtime.generation]]\nid = \"lua-one\"\nlabel = \"Lua 1\"\nplugins_destination = \"lua-old\"\n";
    let placement = "[destinations]\n\"lua-plugins\" = \"lua/plugins\"\n";
    let game = StubGame {
        id: "destination-game",
        operations: &["propose_operations"],
        needle: "",
        accepted: "{}",
        refused: "{}",
        capabilities: &[("infrastructure", infrastructure), ("placement", placement)],
    };
    game.write(&packages);
    let loaded = AddedPackages::load(&packages);

    let set = platform_packages().fixture("the loaded packages");
    let record = set.records().iter().find(|record| return record.id == "destination-game").fixture("the package");
    let outcome = format!("{:?}", record.outcome);
    for undeclared in ["lua-txet", "lua-old"]
    {
        assert!(outcome.contains(&format!("names destination `{undeclared}`")), "{outcome}");
    }
    assert!(!outcome.contains("destination `lua-plugins`"), "{outcome}");
    drop(loaded);
    remove_fixture_tree(&fixture);
}
