//! Readme-driven root refinement keeping files outside the folders a readme names.

use std::fs;
use super::*;

/// A readme that says "copy everything from <folder>" still places the loose
/// files beside a loader subtree that has its own, more specific destination.
#[test]
fn a_readme_folder_root_installs_files_outside_the_specific_roots()
{
    let root = temp_root("readme-residual");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("pack.zip");
    write_zip(
        &package,
        &[
            ("To GTA Root Folder/modloader/Mod/Effects.asi", b"asi"),
            ("To GTA Root Folder/alsoft.ini", b"[general]"),
            (
                "Readme.txt",
                b"Copy everything from the folder \"To GTA Root Folder\" into your GTA San Andreas directory.\n",
            ),
        ],
    );
    run(
        &root,
        &["import", package.to_str().expect("path"), "--game", &game],
    );
    let info = run(
        &root,
        &["mod", "info", "pack", "--game", &game, "--json"],
    );
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    let roots = info.pointer("/roots").and_then(serde_json::Value::as_array).expect("roots");
    assert!(
        roots.iter().any(|root| root["source"]
            .as_str()
            .is_some_and(|source| source.ends_with("alsoft.ini"))
            && root["target"] == "."),
        "the loose config installs at the game root: {info}"
    );
    assert!(
        roots.iter().any(|root| root["source"]
            .as_str()
            .is_some_and(|source| source.contains("modloader"))),
        "the loader subtree keeps its own root: {info}"
    );
    assert!(info
        .pointer("/manual_payloads")
        .and_then(serde_json::Value::as_array)
        .expect("steps")
        .is_empty());
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// A readme that names only some game folders still leaves the others in the
/// game tree: text/ beside the named models/ and data/ is not manual.
#[test]
fn an_unmentioned_game_directory_keeps_its_files_after_readme_refinement()
{
    let root = temp_root("readme-remainder");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("pack.zip");
    write_zip(
        &package,
        &[
            ("models/player.dff", b"model"),
            ("data/handling.cfg", b"data"),
            ("text/american.gxt", b"text"),
            (
                "Readme.txt",
                b"Drag and drop \"models, data\" folders into your game folder.\n",
            ),
        ],
    );
    run(
        &root,
        &["import", package.to_str().expect("path"), "--game", &game],
    );
    let info = run(
        &root,
        &["mod", "info", "pack", "--game", &game, "--json"],
    );
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    let roots = info.pointer("/roots").and_then(serde_json::Value::as_array).expect("roots");
    assert!(
        roots.iter().any(|root| root["source"] == "text"
            && root["target"]
                .as_str()
                .is_some_and(|target| target.ends_with("/text"))),
        "the unmentioned text directory keeps its files: {info}"
    );
    assert!(info
        .pointer("/manual_payloads")
        .and_then(serde_json::Value::as_array)
        .expect("steps")
        .is_empty());
    fs::remove_dir_all(&root).expect("remove fixture");
}
