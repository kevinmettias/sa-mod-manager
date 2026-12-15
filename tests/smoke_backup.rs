//! Control-state snapshots: create, verify and restore exact bytes while
//! removing files that only existed after the snapshot.

mod harness;

use std::fs;

use harness::{remove_at_exit, run, run_failing, temp_root};

fn backup_base() -> std::path::PathBuf
{
    static BASE: std::sync::OnceLock<std::path::PathBuf> =
        std::sync::OnceLock::new();
    return BASE
        .get_or_init(|| {
            let base = std::env::temp_dir().join(format!(
                "sa-mod-manager-smoke-state-backups-{}",
                std::process::id()
            ));
            // SAFETY: one shared value is installed once before any child is
            // spawned; tests in this binary use different game roots.
            unsafe {
                std::env::set_var("SA_MOD_MANAGER_STATE_BACKUP_ROOT", &base);
            }
            remove_at_exit(&base);
            return base;
        })
        .clone();
}

#[test]
fn backups_restore_control_state_and_move_new_files_aside()
{
    let root = temp_root("state-backup");
    let _ = backup_base();
    let state = root.join(".sa-mod-manager");
    fs::create_dir_all(state.join("profiles")).expect("create profiles");
    let profile = state.join("profiles").join("p.json");
    fs::write(
        &profile,
        "{\"version\":1,\"name\":\"p\",\"game_root\":\"G\",\"mods\":[]}\n",
    )
    .expect("write profile");
    fs::write(state.join("active-profile"), "p\n").expect("write active profile");

    let output = run(
        &root,
        &[
            "backup",
            "create",
            "--game",
            root.to_str().expect("root"),
            "--reason",
            "test",
            "--json",
        ],
    );
    let created: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse create");
    let id = created
        .get("id")
        .and_then(serde_json::Value::as_str)
        .expect("snapshot id")
        .to_string();
    assert!(!created.get("in_progress").and_then(serde_json::Value::as_bool).expect("progress"));

    fs::write(&profile, "changed").expect("mutate profile");
    fs::write(state.join("profiles").join("new.json"), "new").expect("add profile");

    let output = run(
        &root,
        &[
            "backup",
            "restore",
            &id,
            "--game",
            root.to_str().expect("root"),
            "--yes",
            "--json",
        ],
    );
    let restored: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse restore");
    assert!(restored.get("restored").and_then(serde_json::Value::as_u64).expect("restored") >= 1);
    assert_eq!(
        fs::read_to_string(&profile).expect("read profile"),
        "{\"version\":1,\"name\":\"p\",\"game_root\":\"G\",\"mods\":[]}\n"
    );
    assert!(!state.join("profiles").join("new.json").exists());

    let output = run(
        &root,
        &[
            "backup",
            "verify",
            &id,
            "--game",
            root.to_str().expect("root"),
            "--json",
        ],
    );
    let verified: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse verify");
    assert!(verified.get("ok").and_then(serde_json::Value::as_bool).expect("verified"));
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn restore_refuses_an_incomplete_snapshot()
{
    let root = temp_root("state-backup-incomplete");
    let backup_root = backup_base();
    let state = root.join(".sa-mod-manager");
    fs::create_dir_all(state.join("profiles")).expect("create profiles");
    fs::write(state.join("profiles").join("p.json"), "one").expect("write profile");
    let output = run(
        &root,
        &[
            "backup",
            "create",
            "--game",
            root.to_str().expect("root"),
            "--json",
        ],
    );
    let created: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse create");
    let id = created.get("id").and_then(serde_json::Value::as_str).expect("snapshot id");
    let games = fs::read_dir(backup_root.join("games")).expect("games dir");
    let manifest = games
        .flatten()
        .map(|game| game.path().join(id).join("manifest.json"))
        .find(|path| path.is_file())
        .expect("snapshot manifest");
    let mut value: serde_json::Value =
        serde_json::from_slice(&fs::read(&manifest).expect("read manifest"))
            .expect("parse manifest");
    value
        .as_object_mut()
        .expect("the snapshot manifest is a JSON object")
        .insert("in_progress".to_string(), serde_json::json!(true));
    fs::write(
        &manifest,
        serde_json::to_string_pretty(&value).expect("serialize manifest"),
    )
    .expect("write manifest");
    let output = run_failing(
        &root,
        &[
            "backup",
            "restore",
            id,
            "--game",
            root.to_str().expect("root"),
            "--yes",
        ],
    );
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(text.contains("interrupted"), "{text}");
    fs::remove_dir_all(&root).expect("remove fixture");
}
