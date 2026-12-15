//! Routing ENB engine files and ENB variant folders to the game root.

use std::fs;
use serde_json::Value;
use super::*;

/// A readme that says to extract the files from an ENB variant folder places
/// that folder's contents at the game root. The engine-file routing must not
/// add a second per-file operation for content the folder already installs.
#[test]
fn enb_folder_install_does_not_duplicate_engine_file_roots()
{
    let root = temp_root("enb-folder");
    let game = root.join("GTAIV");
    fs::create_dir_all(&game).expect("create game dir");
    fs::write(game.join("GTAIV.exe"), b"exe").expect("write exe");
    let game_text = game.display().to_string();
    run(&root, &["init", "--game", &game_text]);
    let package = root.join("wrapper.zip");
    write_zip(
        &package,
        &[
            (
                "Readme.txt",
                b"Extract files from folder WrapperVersion to your game folder.",
            ),
            ("WrapperVersion/d3d9.dll", b"proxy"),
            ("WrapperVersion/enbseries.ini", b"[GLOBAL]"),
            ("WrapperVersion/enbbloom.fx", b"shader"),
        ],
    );
    run(
        &root,
        &[
            "import",
            package.to_str().expect("path"),
            "--game",
            &game_text,
            "--include",
            "WrapperVersion",
        ],
    );
    let info = run(
        &root,
        &["mod", "info", "wrapper", "--game", &game_text, "--json"],
    );
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    let roots = info.get("roots").and_then(Value::as_array).expect("roots");
    assert_eq!(
        roots.len(),
        1,
        "one folder root, not one per engine file: {info}"
    );
    let folder = roots.first().expect("the folder root");
    assert_eq!(folder.get("source").and_then(Value::as_str), Some("WrapperVersion"));
    assert_eq!(
        folder.get("target").and_then(Value::as_str), Some("."),
        "the folder's files land beside the executable, not in a WrapperVersion subfolder"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// ENB engine files named once in a package belong beside the game executable,
/// not in a manual-steps list.
#[test]
fn unique_enb_engine_files_are_routed_to_the_game_root()
{
    let root = temp_root("enb-root");
    let game = root.join("GTAIV");
    fs::create_dir_all(&game).expect("create game dir");
    fs::write(game.join("GTAIV.exe"), b"exe").expect("write exe");
    let game_text = game.display().to_string();
    run(&root, &["init", "--game", &game_text]);
    let package = root.join("enb.zip");
    write_zip(
        &package,
        &[
            ("enbseries.ini", b"[GLOBAL]"),
            ("enbbloom.fx", b"shader"),
            ("enbclouds.bmp", b"texture"),
        ],
    );
    run(
        &root,
        &["import", package.to_str().expect("path"), "--game", &game_text],
    );
    let info = run(
        &root,
        &["mod", "info", "enb", "--game", &game_text, "--json"],
    );
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    let roots = info.get("roots").and_then(Value::as_array).expect("roots");
    let root_for = |source: &str| {
        roots
            .iter()
            .find(|root| root.get("source").and_then(Value::as_str) == Some(source))
            .unwrap_or_else(|| panic!("root {source} listed: {info}"))
    };
    for source in unique_enb_engine_files_are_routed_to_the_game_root_cases()
    {
        assert_eq!(root_for(source).get("target").and_then(Value::as_str), Some("."));
        assert_eq!(root_for(source).get("kind").and_then(Value::as_str), Some("direct-managed"));
    }
    assert!(info
        .get("manual_payloads")
        .and_then(Value::as_array)
        .expect("steps")
        .is_empty());
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// Cases for `unique_enb_engine_files_are_routed_to_the_game_root`, declared apart from the logic that reads them.
fn unique_enb_engine_files_are_routed_to_the_game_root_cases() -> Vec<&'static str>
{
    return vec!["enbseries.ini", "enbbloom.fx", "enbclouds.bmp"];
}
