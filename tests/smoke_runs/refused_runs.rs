//! Runs preflight refuses: no save snapshot is taken, and the preview says the run will not start.

use std::fs;
use super::*;

#[test]
fn a_refused_prepare_run_takes_no_save_snapshot()
{
    let root = temp_root("refused-snapshot");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let saves = root.join("saves");
    fs::create_dir_all(&saves).expect("create saves");
    fs::write(saves.join("GTASAsf1.b"), b"save").expect("write save");
    let saves_flag = saves.display().to_string();

    // A profile whose mod config is missing blocks preflight before any copy.
    let missing = root.join("missing-mod.json");
    write_profile(&root, "blocked", "blocked", &missing);
    run_expect_failure(
        &root,
        &[
            "prepare-run",
            "blocked",
            "--save-root",
            &saves_flag,
            "--game",
            &game,
        ],
    );
    let backups = root.join(".sa-mod-manager").join("save-backups");
    let snapshots = fs::read_dir(&backups)
        .map(|entries| entries.filter_map(|entry| entry.ok()).count())
        .unwrap_or(0);
    assert_eq!(
        snapshots, 0,
        "a refused preflight must not consume save-snapshot retention"
    );

    // The same profile, once valid, prepares and takes exactly one snapshot.
    let source = root.join("sources").join("ok");
    make_payload(&source, "ok.txt");
    write_mod_config(&root, "ok", &source, "modloader/Ok", "modloader");
    let config = root
        .join(".sa-mod-manager")
        .join("mods")
        .join("ok")
        .join("mod.json");
    write_profile(&root, "blocked", "ok", &config);
    run(
        &root,
        &[
            "prepare-run",
            "blocked",
            "--save-root",
            &saves_flag,
            "--game",
            &game,
        ],
    );
    let snapshots = fs::read_dir(&backups)
        .map(|entries| entries.filter_map(|entry| entry.ok()).count())
        .unwrap_or(0);
    assert_eq!(
        snapshots, 1,
        "a prepared run takes its automatic snapshot"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_run_preview_says_a_package_awaiting_review_stops_the_run()
{
    // `plan-run` said a run skips a package awaiting review. The run refuses
    // the whole profile until the package is approved, and only skips it
    // when forced, so the preview sent the user to a run that never starts.
    let root = temp_root("review_preview");
    let game = root.display().to_string();
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &game]);
    let source = root.join("sources").join("held");
    make_payload(&source, "held.txt");
    write_mod_config(&root, "held", &source, "modloader/held", "modloader");
    let config = root.join(".sa-mod-manager").join("mods").join("held").join("mod.json");
    let mut document: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&config).expect("read mod.json")).expect("parse mod.json");
    document
        .as_object_mut()
        .expect("mod.json holds an object")
        .insert("review".to_string(), serde_json::Value::String("needs-review".to_string()));
    fs::write(&config, document.to_string()).expect("mark the package for review");
    write_profile(&root, "held", "held", &config);

    let preview = run(&root, &["plan-run", "held", "--game", &game]);
    run_expect_failure(&root, &["prepare-run", "held", "--game", &game]);

    let text = String::from_utf8_lossy(&preview.stdout);
    assert!(text.contains("awaiting review"), "{text}");
    assert!(!text.contains("the run skips them"), "{text}");
    assert!(text.contains("refuses"), "the preview says the run does not start: {text}");
    fs::remove_dir_all(&root).expect("remove fixture");
}
