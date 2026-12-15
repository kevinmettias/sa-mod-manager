//! Routing root `Shaders`/`Textures` folders and ready-made `reshade-shaders` trees under `reshade-shaders/`.

use std::fs;
use serde_json::Value;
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
    let roots = info.get("roots").and_then(Value::as_array).expect("roots");
    let root_for = |source: &str| {
        roots
            .iter()
            .find(|root| root.get("source").and_then(Value::as_str) == Some(source))
            .unwrap_or_else(|| panic!("root {source} listed: {info}"))
    };
    let field = |source: &str, name: &str| root_for(source).get(name).and_then(Value::as_str);
    assert_eq!(field("Shaders", "target"), Some("reshade-shaders/Shaders"));
    assert_eq!(field("Shaders", "kind"), Some("direct-managed"));
    assert_eq!(field("Textures", "target"), Some("reshade-shaders/Textures"));
    assert!(info
        .get("manual_payloads")
        .and_then(Value::as_array)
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
    let roots = info.get("roots").and_then(Value::as_array).expect("roots");
    let tree = roots
        .iter()
        .find(|root| root.get("source").and_then(Value::as_str) == Some("Preset/reshade-shaders"))
        .unwrap_or_else(|| panic!("the tree is a root: {info}"));
    assert_eq!(tree.get("target").and_then(Value::as_str), Some("reshade-shaders"), "{info}");
    assert!(
        info.get("manual_payloads").and_then(Value::as_array).expect("steps").is_empty(),
        "{info}"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}
