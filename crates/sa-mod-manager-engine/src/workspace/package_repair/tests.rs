//! Repairing a mod.json's lossy package path.

use super::*;
use crate::prelude::{FixtureValue, env, fs, unix_now};

#[test]
fn a_double_encoded_path_is_recovered_when_the_real_file_exists()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-lossy-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("create fixture");
    let real = root.join("Anima\u{00e7}\u{00e3}o de Ferimento.rar");
    fs::write(&real, b"archive").expect("write fixture");
    let cedilla = real.display()
        .to_string()
        .replace('\u{00e7}', "\u{00c3}\u{00a7}");
    let repaired = cedilla.replace('\u{00e3}', "\u{00c3}\u{00a3}");
    let mojibake = PathBuf::from(repaired);
    assert!(!mojibake.exists());
    assert_eq!(repair_lossy_path(&mojibake), Some(real.clone()));
    assert_eq!(
        repair_lossy_path(&real),
        None,
        "a correct path is never rewritten"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn repairing_a_mod_config_updates_only_the_package_path()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-lossy-config-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let config_dir = state.join("mods").join("moved");
    fs::create_dir_all(&config_dir).fixture("create fixture");
    let real = root.join("Anima\u{00e7}\u{00e3}o.7z");
    fs::write(&real, b"archive").fixture("write fixture");
    let mojibake = real
        .display()
        .to_string()
        .replace('\u{00e7}', "\u{00c3}\u{00a7}")
        .replace('\u{00e3}', "\u{00c3}\u{00a3}");
    let config_path = config_dir.join("mod.json");
    fs::write(
        &config_path,
        serde_json::to_string_pretty(&serde_json::json!({
            "version": 1,
            "id": "moved",
            "package": mojibake,
            "enabled": true,
            "hand_note": "keep me",
            "install_roots": [{"source": "files", "target": "CLEO", "kind": "cleo", "enabled": true, "optional": false}]
        }))
        .fixture("serialize config"),
    )
    .fixture("write config");
    let repaired = repair_mod_config_package(&root, "moved").fixture("repair");
    assert_eq!(repaired, real);
    let written: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(&config_path).fixture("read config"),
    )
    .fixture("parse config");
    assert_eq!(written.pointer("/package"), Some(&serde_json::json!(real.display().to_string())));
    assert_eq!(written.pointer("/hand_note"), Some(&serde_json::json!("keep me")));
    assert_eq!(written.pointer("/install_roots/0/target"), Some(&serde_json::json!("CLEO")));
    fs::remove_dir_all(&root).fixture("remove fixture");
}
