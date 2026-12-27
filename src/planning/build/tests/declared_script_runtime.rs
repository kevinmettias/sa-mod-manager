//! Where script plugins land for a game whose package declares generations of
//! its script runtime.

use super::super::script_plugin_placement::{ScriptPluginPlacement, place_script_plugins_for_runtime};
use super::*;
use crate::prelude::FixtureValue;
use crate::test_support::MadeUpGame;

/// Where a plugin bound for the declared plugin folder goes, and what is said
/// about it, for a mod that holds `files`.
fn placed_plugin(game_root: &Path, source: &str, files: &[&str]) -> (PathBuf, Vec<String>)
{
    let entries: Vec<PackageEntry> =
        files.iter().map(|file| return PackageEntry { path: (*file).to_string(), size: 1, is_dir: false }).collect();
    let mut operations = [InstallOperation {
        source_root: source.to_string(),
        target_kind: TargetKind::DIRECT_MANAGED,
        target_root: game_root.join("lua").join("plugins"),
        file_count: 1,
        total_bytes: 1,
        notes: Vec::new(),
        optional: false,
    }];
    let mut warnings = Vec::new();
    let placement = ScriptPluginPlacement { game_root, entries: &entries };
    place_script_plugins_for_runtime(&placement, &mut operations, &mut warnings);
    let [operation] = operations;
    let folder = operation.target_root.strip_prefix(game_root).fixture("inside the game").to_path_buf();
    return (folder, warnings);
}

#[test]
fn plugins_follow_the_generation_the_package_declares()
{
    let old = MadeUpGame::with_script_host("script-host-one", "lua-one");
    let (folder, warnings) = placed_plugin(old.root(), "tool.luax", &["tool.luax"]);
    assert_eq!(folder, Path::new("lua"), "the older generation loads from its own destination");
    assert!(warnings.iter().any(|line| return line.contains("loads plugins from lua/ only")), "{warnings:?}");
    drop(old);

    let new = MadeUpGame::with_script_host("script-host-two", "lua-two");
    let (folder, warnings) = placed_plugin(new.root(), "tool.luax", &["tool.luax"]);
    assert_eq!(folder, Path::new("lua/plugins"));
    assert!(warnings.is_empty(), "{warnings:?}");

    // A package that brings the runtime replaces the installed generation, and
    // its own layout says which one it is.
    let (folder, _) = placed_plugin(new.root(), "lua/tool.luax", &["lua.asi", "lua/tool.luax"]);
    assert_eq!(folder, Path::new("lua"));
}

#[test]
fn a_game_without_a_script_runtime_keeps_the_declared_folder()
{
    let game = MadeUpGame::without_loaders("no-script-host");
    let (folder, warnings) = placed_plugin(game.root(), "lua/tool.luax", &["lua.asi", "lua/tool.luax"]);
    assert_eq!(folder, Path::new("lua/plugins"));
    assert!(warnings.is_empty(), "{warnings:?}");
}
