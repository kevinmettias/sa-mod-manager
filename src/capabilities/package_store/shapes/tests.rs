//! Which package's shapes are tried first does not hang on what the packages are called.

use super::super::{PACKAGE_CONTRACT, PACKAGE_MANIFEST_NAME, PackageRoots, load_packages};
use super::*;
use crate::model::classify_package_shape;
use crate::prelude::FixtureValue;
use crate::test_support::{remove_fixture_tree, test_fixture_root};

const GENERAL_SHAPES: &str = r#"
[[shape]]
id = "script-folder"
label = "Script folder"
rule = "top-folder-any"
folders = ["scripts"]

[[shape]]
id = "wrapped"
label = "Wrapped"
rule = "single-top-folder"

[[shape]]
id = "anything"
label = "Anything"
rule = "fallback"
"#;

const TRACK_SHAPES: &str = r#"
[[shape]]
id = "track"
label = "Track"
rule = "any-extension"
extensions = ["trk"]
"#;

fn write_package(root: &Path, id: &str, depends: &[&str], files: &[(&str, &str)])
{
    let directory = root.join(id);
    fs::create_dir_all(&directory).fixture("create the package");
    let quoted = |names: Vec<&str>| {
        return names
            .into_iter()
            .map(|name| return format!("\"{name}\""))
            .collect::<Vec<String>>()
            .join(", ");
    };
    let manifest = format!(
        "id = \"{id}\"\nversion = \"1.0.0\"\ncontract = \"{PACKAGE_CONTRACT}\"\nadapter = \"{id}\"\ndepends = [{}]\ncapabilities = [{}]\n",
        quoted(depends.to_vec()),
        quoted(files.iter().map(|(name, _)| return *name).collect())
    );
    fs::write(directory.join(PACKAGE_MANIFEST_NAME), manifest).fixture("write the manifest");
    for (name, text) in files
    {
        let file = if *name == "package-shapes" { "shapes" } else { *name };
        fs::write(directory.join(format!("{file}.toml")), text).fixture("write a capability file");
    }
}

fn shape_of(set: &PackageSet, game: Option<&str>, path: &str) -> String
{
    let entries = [PackageEntry { path: path.to_string(), size: 0, is_dir: false }];
    let game = game.map(|id| return set.resolved(id).fixture("the game loads"));
    let rules = set.shape_rules(game.as_ref());
    return classify_package_shape(&entries, &rules).as_str().to_string();
}

fn load(fixture: &Path) -> PackageSet
{
    return load_packages(&PackageRoots {
        configured: Vec::new(),
        installed: fixture.join("installed"),
        bundled: fixture.join("bundled"),
    })
    .fixture("load the packages");
}

#[test]
fn a_shape_of_a_shared_package_is_reached_whatever_the_package_is_called()
{
    for (general, tracks) in [("a-general", "z-tracks"), ("z-general", "a-tracks")]
    {
        let fixture = test_fixture_root("shapes-shared");
        let bundled = fixture.join("bundled");
        write_package(&bundled, general, &[], &[("package-shapes", GENERAL_SHAPES)]);
        write_package(&fixture.join("installed"), tracks, &[general], &[("package-shapes", TRACK_SHAPES)]);
        let set = load(&fixture);

        assert_eq!(shape_of(&set, None, "Wrapper/one.trk"), "track", "{tracks}");
        assert_eq!(
            shape_of(&set, None, "scripts/one.trk"),
            "track",
            "{tracks} goes before the package it depends on"
        );
        assert_eq!(shape_of(&set, None, "Wrapper/one.txt"), "wrapped");
        remove_fixture_tree(&fixture);
    }
}

#[test]
fn a_games_own_shapes_come_first_for_it_and_never_reach_another_game()
{
    let own = r#"
[[shape]]
id = "game-scripts"
label = "Scripts of the game"
rule = "top-folder-any"
folders = ["scripts"]
"#;
    for game in ["a-game", "z-game"]
    {
        let fixture = test_fixture_root("shapes-game");
        let bundled = fixture.join("bundled");
        let discovery = |name: &str| {
            return format!("[discovery]\nexecutables = [\"{name}.exe\"]\n");
        };
        write_package(&bundled, "general", &[], &[("package-shapes", GENERAL_SHAPES)]);
        write_package(&bundled, game, &[], &[("package-shapes", own), ("discovery", &discovery(game))]);
        write_package(&bundled, "other", &[], &[("discovery", &discovery("other"))]);
        let set = load(&fixture);

        assert_eq!(shape_of(&set, Some(game), "scripts/one.lua"), "game-scripts");
        assert_eq!(shape_of(&set, Some("other"), "scripts/one.lua"), "script-folder");
        assert_eq!(shape_of(&set, None, "scripts/one.lua"), "script-folder");
        remove_fixture_tree(&fixture);
    }
}
