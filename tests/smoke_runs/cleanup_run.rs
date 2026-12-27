//! Cleaning up a run restores the game: activation and incremental runs undone, files the game changed kept in the trash, install journals refused.

use std::fs;
use std::path::PathBuf;
use serde_json::Value;
use super::*;

#[test]
fn sa_activation_incremental_and_cleanup_are_reversible()
{
    let root = temp_root("sa");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let folder_loader = root.join("modloader");
    fs::create_dir_all(&folder_loader).expect("create modloader");
    let ini = folder_loader.join("modloader.ini");
    let original_ini = b"[Folder.Config]\nProfile = Default\n".to_vec();
    fs::write(&ini, &original_ini).expect("write ini");

    run(&root, &["init", "--game", &root.display().to_string()]);
    let source = root.join("sources").join("smoke");
    make_payload(&source, "smoke.txt");
    write_mod_config(&root, "smoke", &source, "modloader/SmokeMod", "modloader");
    let config = root
        .join(".sa-mod-manager")
        .join("mods")
        .join("smoke")
        .join("mod.json");
    write_profile(&root, "smoke", "smoke", &config);

    run(
        &root,
        &[
            "prepare-run",
            "smoke",
            "--activate",
            "--game",
            &root.display().to_string(),
        ],
    );
    let activated = fs::read_to_string(&ini).expect("read activated ini");
    assert!(activated.contains("Profile = SAMM_smoke"));
    assert!(root.join("modloader").join("SmokeMod").join("smoke.txt").is_file());

    // Journal txids are second-granular; separate the two runs.
    std::thread::sleep(std::time::Duration::from_millis(1100)); // flakiness: allow: journals are named by whole seconds; the sleep starts the second run in a later second
    // A second materialization must not copy anything again.
    run(
        &root,
        &["prepare-run", "smoke", "--game", &root.display().to_string()],
    );
    let second = fs::read_to_string(latest_journal(&root)).expect("read second journal");
    assert!(
        !second.lines().any(|line| line.starts_with("copy=") || line.starts_with("new=")),
        "incremental run copied files: {second}"
    );

    // A machine-readable deploy report names the journal a tool can hand back
    // to cleanup-run and the arguments a launched run would use.
    let report = run(
        &root,
        &[
            "prepare-run",
            "smoke",
            "--json",
            "--game",
            &root.display().to_string(),
        ],
    );
    let report: serde_json::Value =
        serde_json::from_slice(&report.stdout).expect("parse prepare-run report");
    assert_eq!(report.get("profile").and_then(Value::as_str), Some("smoke"));
    assert_eq!(report.get("launched").and_then(Value::as_bool), Some(false));
    assert_eq!(report.get("launch_args").and_then(Value::as_array).map(Vec::len), Some(0));
    let journal = report
        .get("journal")
        .and_then(Value::as_str)
        .expect("report names a journal");
    assert!(PathBuf::from(journal).is_file(), "{journal}");

    // Clean newest first, then the activation run.
    let mut journals: Vec<PathBuf> = fs::read_dir(root.join(".sa-mod-manager").join("journals"))
        .expect("journals")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .collect();
    // By creation time, as the window orders them: two runs in one second
    // share a stem, and the later one's `-1` sorts before `.journal` by name.
    journals.sort_by_key(|journal| journal_created(journal));
    for journal in journals.iter().rev()
    {
        run(
            &root,
            &[
                "cleanup-run",
                &journal.display().to_string(),
                "--game",
                &root.display().to_string(),
            ],
        );
    }
    assert_eq!(
        fs::read(&ini).expect("read restored ini"),
        original_ini,
        "cleanup must restore modloader.ini byte-for-byte"
    );
    assert!(!root.join("modloader").join("SmokeMod").join("smoke.txt").exists());
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_file_the_game_changed_during_a_run_is_kept_and_the_run_cleaned_up()
{
    // Mods rewrite their own settings while the game runs: a CLEO script its
    // ini, ReShade its ReShade.ini and preset, ENB its enbseries.ini. Cleanup
    // compared every deployed file with the bytes the run copied and refused
    // on the first that differed, so after a play session the run stayed in
    // the game folder and every retry refused the same way. The changed bytes
    // now go to the trash, where `trash restore` gets them back, and the game
    // folder is restored.
    let root = temp_root("changed_during_run");
    let game = root.display().to_string();
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    fs::create_dir_all(root.join("CLEO")).expect("create the CLEO folder");
    fs::write(root.join("CLEO").join("tuner.ini"), b"original settings").expect("write the game's own ini");
    run(&root, &["init", "--game", &game]);
    let package = root.join("tuner.zip");
    write_zip(
        &package,
        &[
            ("CLEO/tuner.cs", b"script"),
            ("CLEO/tuner.ini", b"mod defaults"),
            ("CLEO/extra.ini", b"extra defaults"),
        ],
    );
    run(&root, &["import", &package.display().to_string(), "--game", &game]);
    let config = root.join(".sa-mod-manager").join("mods").join("tuner").join("mod.json");
    run(&root, &["profile-add", "tuner", &config.display().to_string(), "--game", &game]);
    run(&root, &["prepare-run", "tuner", "--game", &game]);
    let replaced = root.join("CLEO").join("tuner.ini");
    let created = root.join("CLEO").join("extra.ini");
    assert_eq!(fs::read(&replaced).expect("the run deployed the ini"), b"mod defaults");
    fs::write(&replaced, b"settings saved in game").expect("the game rewrites the replaced ini");
    fs::write(&created, b"extra saved in game").expect("the game rewrites the created ini");

    let journal = latest_journal(&root);
    run(&root, &["cleanup-run", &journal.display().to_string(), "--game", &game]);

    assert_eq!(fs::read(&replaced).expect("the original is back"), b"original settings");
    assert!(!created.exists(), "the file the run created is removed");
    assert!(!root.join("CLEO").join("tuner.cs").exists(), "the run is cleaned up");
    let listing = run(&root, &["trash", "list", "--json", "--game", &game]);
    let batches: serde_json::Value = serde_json::from_slice(&listing.stdout).expect("parse the trash listing");
    let mut kept = Vec::new();
    for batch in batches.as_array().expect("a list of batches")
    {
        let folder = PathBuf::from(batch["path"].as_str().expect("a batch path"));
        for entry in batch["entries"].as_array().expect("batch entries")
        {
            let trashed = folder.join(entry["trashed"].as_str().expect("a trashed path"));
            kept.push(fs::read(trashed).expect("read a kept file"));
        }
    }
    kept.sort();
    assert_eq!(kept, vec![b"extra saved in game".to_vec(), b"settings saved in game".to_vec()]);
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn cleanup_run_given_an_install_journal_still_refuses_a_changed_file()
{
    // A run's cleanup keeps a file the game changed during play in the trash
    // and restores the game. `cleanup-run` applied that to any journal, so a
    // permanent install's journal given to it by mistake was rolled back over
    // an edit made since the install (the edit moved to the trash), where
    // `rollback` refuses: an install or edit since owns the file.
    let root = temp_root("cleanup_install_journal");
    let game = root.display().to_string();
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &game]);
    let package = root.join("permanent.zip");
    write_zip(&package, &[("CLEO/permanent.cs", b"installed")]);
    run(&root, &["install", &package.display().to_string(), "--permanent", "--game", &game]);
    let installed = root.join("CLEO").join("permanent.cs");
    assert_eq!(fs::read(&installed).expect("installed"), b"installed");
    fs::write(&installed, b"edited since").expect("edit the installed file");

    let journal = latest_journal(&root);
    let refused = run_expect_failure(&root, &["cleanup-run", &journal.display().to_string(), "--game", &game]);

    let message = String::from_utf8_lossy(&refused.stderr);
    assert!(message.contains("rollback conflict"), "{message}");
    assert_eq!(fs::read(&installed).expect("still there"), b"edited since", "the edit is untouched");
    fs::remove_dir_all(&root).expect("remove fixture");
}
