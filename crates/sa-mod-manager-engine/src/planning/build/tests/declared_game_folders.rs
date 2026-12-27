//! Where the files of a mod land for a game whose package declares folders and components.

use super::super::super::analyze_package;
use super::*;
use crate::prelude::FixtureValue;
use crate::test_support::{AddedPackages, StubGame, remove_fixture_tree, test_fixture_root};

/// The game files a mod with `files` installs, for a game with these capability files.
fn installed_files(capabilities: &[(&str, &str)], files: &[&str]) -> Vec<String>
{
    let fixture = test_fixture_root("declared-game-folders");
    let game = StubGame {
        id: "folder-game",
        operations: &["propose_operations"],
        needle: "",
        accepted: "{}",
        refused: "{}",
        capabilities,
    };
    game.write(&fixture.join("packages"));
    let game_root = fixture.join("game");
    game.install(&game_root);
    let package = fixture.join("sample");
    for file in files
    {
        let path = package.join(file);
        fs::create_dir_all(path.parent().fixture("the folder of the file")).fixture("create it");
        fs::write(&path, file).fixture("write a file of the mod");
    }
    let loaded = AddedPackages::load(&fixture.join("packages"));
    let report = analyze_package(&package, &game_root).fixture("analyze the mod");
    let options = CommandOptions {
        game_root: game_root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let plan = build_install_plan(&report, &options);
    let mut installed = Vec::new();
    for operation in &plan.operations
    {
        let target = operation.target_root.strip_prefix(&game_root).fixture("inside the game");
        for file in files
        {
            if let Some(inside) = path_inside(&operation.source_root, file)
            {
                installed.push(normalize_path(&target.join(inside).to_string_lossy()));
            }
        }
    }
    installed.sort();
    drop(loaded);
    remove_fixture_tree(&fixture);
    return installed;
}

/// What is left of `file` below the folder an operation copies. A single file goes into the target
/// folder under its own name.
fn path_inside(source_root: &str, file: &str) -> Option<String>
{
    if source_root == "."
    {
        return Some(file.to_string());
    }
    if source_root == file
    {
        return Some(file_name(file).to_string());
    }
    return file
        .strip_prefix(source_root)
        .and_then(|rest| return rest.strip_prefix('/'))
        .map(str::to_string);
}

const CONTENT_FOLDER: &str = r#"
game_directories = ["Content"]

[destinations]
modloader = "Mods/{package}"
"#;

#[test]
fn a_mod_that_is_one_folder_of_the_game_keeps_the_name_of_that_folder()
{
    let placement = [("placement", CONTENT_FOLDER)];
    assert_eq!(
        installed_files(&placement, &["Content/Textures/sky.dds"]),
        ["Mods/sample/Content/Textures/sky.dds"]
    );
    assert_eq!(
        installed_files(&placement, &["Wrapper/Content/Textures/sky.dds"]),
        ["Mods/sample/Content/Textures/sky.dds"],
        "a wrapper around the folder is still left out"
    );
}

const COMPONENT_DESTINATIONS: &str = r#"
[destinations]
tracks = "Data/Tracks"
sound-bank = "Data/Sounds"
"#;

#[test]
fn a_component_of_a_game_goes_where_its_strategy_says_and_keeps_its_folders()
{
    let components = r#"
[[component]]
id = "track"
suffixes = [".trk"]
strategy = "tracks"
source_root = "top"

[[component]]
id = "sound-bank"
suffixes = [".bank"]
"#;
    let capabilities = [("placement", COMPONENT_DESTINATIONS), ("components", components)];
    assert_eq!(
        installed_files(&capabilities, &["Pack/city/night/one.trk", "Pack/city/two.trk"]),
        ["Data/Tracks/city/night/one.trk", "Data/Tracks/city/two.trk"]
    );
    assert_eq!(
        installed_files(&capabilities, &["Pack/horn.bank"]),
        ["Data/Sounds/horn.bank"],
        "a component without a strategy goes to the destination with its id"
    );
}

#[test]
fn a_component_of_a_game_can_be_held_to_the_top_folder_or_only_named()
{
    let components = r#"
[[component]]
id = "track"
contains = ["tracks"]
strategy = "tracks"
root_only = true

[[component]]
id = "note"
suffixes = [".note"]
strategy = "sound-bank"
route = false
"#;
    let capabilities = [("placement", COMPONENT_DESTINATIONS), ("components", components)];
    assert_eq!(installed_files(&capabilities, &["Tracks/one.trk"]), ["Data/Tracks/one.trk"]);
    for elsewhere in ["Pack/tracks/one.trk", "Pack/one.note"]
    {
        let installed = installed_files(&capabilities, &[elsewhere]);
        assert!(
            !installed.iter().any(|file| return file.starts_with("Data/")),
            "{elsewhere}: {installed:?}"
        );
    }
}
