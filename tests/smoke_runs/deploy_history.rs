//! The deploy history a run records: a launched run rolled back, and a run the history cannot record.

use std::fs;
use super::*;

#[cfg(windows)]
#[test]
fn a_launched_run_that_was_cleaned_up_is_not_recorded_as_still_deployed()
{
    // `prepare-run --launch` launches, waits and rolls the run back inside
    // the call; the CLI recorded the "prepared" deploy event only afterwards,
    // so the history ended in "prepared" and every reader of it (completion
    // evidence, the Steam shim's leftover-run warning) saw a run still in
    // place after a normal play session.
    let root = temp_root("launch-deploy-history");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &root.display().to_string()]);
    let source = root.join("sources").join("smoke");
    make_payload(&source, "smoke.txt");
    write_mod_config(&root, "smoke", &source, "modloader/SmokeMod", "modloader");
    let config = root
        .join(".sa-mod-manager")
        .join("mods")
        .join("smoke")
        .join("mod.json");
    let shell = std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string());
    let profile = serde_json::json!({
        "version": 1,
        "name": "smoke",
        "mods": [{"id": "smoke", "enabled": true, "load_order": 100, "config": config.display().to_string()}],
        "launch_executable": shell,
        "launch_args": ["/C", "exit 0"]
    });
    let profiles = root.join(".sa-mod-manager").join("profiles");
    fs::create_dir_all(&profiles).expect("create profiles");
    fs::write(profiles.join("smoke.json"), profile.to_string()).expect("write profile");

    run(
        &root,
        &["prepare-run", "smoke", "--launch", "--game", &root.display().to_string()],
    );

    assert!(
        !root.join("modloader").join("SmokeMod").join("smoke.txt").exists(),
        "the launched run was rolled back"
    );
    let history = fs::read_to_string(root.join(".sa-mod-manager").join("deploy-history.jsonl"))
        .expect("read deploy history");
    let kinds: Vec<String> = history
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter_map(|event| event.get("kind").and_then(serde_json::Value::as_str).map(str::to_string))
        .collect();
    assert_eq!(
        kinds,
        vec!["prepared".to_string(), "rolled-back".to_string()],
        "the run was prepared, then rolled back"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_run_the_deploy_history_cannot_record_is_not_left_in_the_game()
{
    // A run prepared from the command line is tracked only by the deploy
    // history: it is how gc knows the run's journal and backups are still
    // needed. A history that could not be written was only warned about, so
    // the run stayed in the game folder untracked, and a later gc could prune
    // the originals its cleanup restores. A UI launch that cannot be tracked
    // is rolled back; so is this.
    let root = temp_root("untracked-run");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &root.display().to_string()]);
    let source = root.join("sources").join("untracked");
    make_payload(&source, "untracked.txt");
    write_mod_config(&root, "untracked", &source, "modloader/Untracked", "modloader");
    let config = root
        .join(".sa-mod-manager")
        .join("mods")
        .join("untracked")
        .join("mod.json");
    write_profile(&root, "untracked", "untracked", &config);
    // The history cannot be written: its path is a folder.
    fs::create_dir_all(root.join(".sa-mod-manager").join("deploy-history.jsonl"))
        .expect("block the deploy history");

    let failure = run_failing(
        &root,
        &["prepare-run", "untracked", "--game", &root.display().to_string()],
    );

    let message = String::from_utf8_lossy(&failure.stderr);
    assert!(message.contains("deploy history"), "{message}");
    assert!(
        !root.join("modloader").join("Untracked").join("untracked.txt").exists(),
        "the untracked run is rolled back"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}
