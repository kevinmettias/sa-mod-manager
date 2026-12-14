//! Routing root `Shaders`/`Textures` folders and ready-made `reshade-shaders` trees under `reshade-shaders/`.

use std::fs;
use super::*;

/// A ReShade shader distribution's root `Shaders`/`Textures` folders belong
/// under `reshade-shaders/`, not at the game root or in a manual-step list.
#[test]
fn reshade_shader_folders_are_routed_under_reshade_shaders()
{
    let root = temp_root("reshade-shaders");
    fs::write(root.join("GTA5.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("reshade.zip");
    write_zip(
        &package,
        &[
            ("Shaders/rtgi.fx", b"shader"),
            ("Shaders/RTGI/common.fxh", b"include"),
            ("Textures/noise.png", b"texture"),
        ],
    );
    run(
        &root,
        &["import", package.to_str().expect("path"), "--game", &game],
    );
    let info = run(
        &root,
        &["mod", "info", "reshade", "--game", &game, "--json"],
    );
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    let roots = info["roots"].as_array().expect("roots");
    let root_for = |source: &str| {
        roots
            .iter()
            .find(|root| root["source"] == source)
            .unwrap_or_else(|| panic!("root {source} listed: {info}"))
    };
    assert_eq!(root_for("Shaders")["target"], "reshade-shaders/Shaders");
    assert_eq!(root_for("Shaders")["kind"], "direct-managed");
    assert_eq!(root_for("Textures")["target"], "reshade-shaders/Textures");
    assert!(info["manual_payloads"]
        .as_array()
        .expect("steps")
        .is_empty());
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// A ReShade preset ships its `reshade-shaders` tree ready-made, usually
/// under the preset's own folder. Only root-level `Shaders`/`Textures` folders
/// were recognised, so the tree was left to place by hand and the preset ran
/// without its shaders.
#[test]
fn a_ready_reshade_shaders_tree_installs_by_name()
{
    let root = temp_root("reshade-tree");
    fs::write(root.join("GTA5.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("preset.zip");
    write_zip(
        &package,
        &[
            ("Preset/reshade-shaders/Shaders/Bloom.fx", b"shader"),
            ("Preset/reshade-shaders/Shaders/Common.fxh", b"include"),
            ("Preset/reshade-shaders/Textures/lut.png", b"texture"),
            ("Preset/ReShade.ini", b"[GENERAL]"),
        ],
    );
    run(&root, &["import", package.to_str().expect("path"), "--game", &game]);
    let info = run(&root, &["mod", "info", "preset", "--game", &game, "--json"]);
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    let roots = info["roots"].as_array().expect("roots");
    let tree = roots
        .iter()
        .find(|root| root["source"] == "Preset/reshade-shaders")
        .unwrap_or_else(|| panic!("the tree is a root: {info}"));
    assert_eq!(tree["target"], "reshade-shaders", "{info}");
    assert!(info["manual_payloads"].as_array().expect("steps").is_empty(), "{info}");
    fs::remove_dir_all(&root).expect("remove fixture");
}
