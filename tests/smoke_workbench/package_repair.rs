//! Repairing a mod's double-encoded package path.

use std::fs;
use super::*;

#[test]
fn mod_repair_package_fixes_a_double_encoded_path()
{
    let root = temp_root("repair-package");
    let state = root.join(".sa-mod-manager").join("mods").join("moved");
    fs::create_dir_all(&state).expect("create mod state");
    let real = root.join("Anima\u{00e7}\u{00e3}o.rar");
    fs::write(&real, b"archive").expect("write archive");
    let mojibake = real
        .display()
        .to_string()
        .replace('\u{00e7}', "\u{00c3}\u{00a7}")
        .replace('\u{00e3}', "\u{00c3}\u{00a3}");
    let config_path = state.join("mod.json");
    fs::write(
        &config_path,
        serde_json::to_string_pretty(&serde_json::json!({
            "version": 1,
            "id": "moved",
            "package": mojibake,
            "enabled": true,
            "install_roots": []
        }))
        .expect("serialize config"),
    )
    .expect("write config");
    let game = root.to_str().expect("fixture path");
    let output = run(&root, &["mod", "repair-package", "moved", "--game", game]);
    let message = String::from_utf8_lossy(&output.stdout);
    assert!(message.contains("package path repaired"), "{message}");
    let written: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(&config_path).expect("read config"),
    )
    .expect("parse config");
    assert_eq!(written.get("package"), Some(&serde_json::json!(real.display().to_string())));
    fs::remove_dir_all(&root).expect("remove fixture");
}
