//! Editing the manager's own config.json, including one saved with a byte-order mark.

use std::fs;
use super::*;

#[test]
fn config_set_edits_a_config_saved_with_a_byte_order_mark()
{
    // Every settings reader takes a config.json saved with a UTF-8
    // byte-order mark (Windows PowerShell, Notepad), but `config set` parsed
    // it as plain JSON and refused it as invalid. The config is this test's
    // own, never the user's.
    let root = temp_root("config-set-bom");
    let config = root.join("config.json");
    fs::write(&config, "\u{feff}{\"allow_cloud_saves\": false}\n").expect("write config");

    let output = std::process::Command::new(binary())
        .current_dir(&root)
        .env("SA_MOD_MANAGER_CONFIG", &config)
        .env("SA_MOD_MANAGER_STATE_BACKUP_ROOT", root.join("state-backups"))
        .env("SA_MOD_MANAGER_NO_METADATA_FETCH", "1")
        .args(["config", "set", "allow_cloud_saves", "true"])
        .output()
        .expect("run sa-mod-manager");

    assert!(output.status.success(), "config set takes it: {}", String::from_utf8_lossy(&output.stderr));
    let text = fs::read_to_string(&config).expect("read config");
    let saved: serde_json::Value =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).expect("parse config");
    assert_eq!(saved.get("allow_cloud_saves"), Some(&serde_json::json!(true)));
}
