//! Which files a run deploys: skipped files and per-file winner overrides over load order.

use std::fs;
use super::*;

#[test]
fn skipped_files_are_not_materialized()
{
    let root = temp_root("skip");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &root.display().to_string()]);
    let source = root.join("sources").join("skip");
    make_payload(&source, "keep.txt");
    fs::write(source.join("payload").join("skip.txt"), b"skip").expect("write payload");
    write_mod_config(&root, "skip", &source, "modloader/SkipMod", "modloader");
    let config = root
        .join(".sa-mod-manager")
        .join("mods")
        .join("skip")
        .join("mod.json");
    write_profile_with_skip(&root, "skip", "skip", &config, &["skip.txt"]);

    run(
        &root,
        &["prepare-run", "skip", "--game", &root.display().to_string()],
    );
    let target = root.join("modloader").join("SkipMod");
    assert!(target.join("keep.txt").is_file());
    assert!(!target.join("skip.txt").exists(), "skipped file was copied");
    let journal_path = latest_journal(&root);
    let journal = fs::read_to_string(&journal_path).expect("read journal");
    assert!(journal.contains("skip_file=skip.txt"));
    run(
        &root,
        &[
            "cleanup-run",
            &journal_path.display().to_string(),
            "--game",
            &root.display().to_string(),
        ],
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// The two mods' payload texts, by source folder name.
pub(super) const SAMPLE_CONFLICT_CONTENTS: [(&str, &str); 2] = [("a", "from-a"), ("b", "from-b")];

#[test]
fn file_winner_override_beats_later_load_order()
{
    let root = temp_root("winner");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &root.display().to_string()]);
    let source_a = root.join("sources").join("a");
    let source_b = root.join("sources").join("b");
    for (name, content) in SAMPLE_CONFLICT_CONTENTS
    {
        let source = root.join("sources").join(name);
        fs::create_dir_all(source.join("payload")).expect("create source");
        fs::write(source.join("payload").join("same.txt"), content).expect("write payload");
    }
    write_mod_config(&root, "a", &source_a, "modloader/WinMod", "modloader");
    write_mod_config(&root, "b", &source_b, "modloader/WinMod", "modloader");
    let config_a = root
        .join(".sa-mod-manager")
        .join("mods")
        .join("a")
        .join("mod.json");
    let config_b = root
        .join(".sa-mod-manager")
        .join("mods")
        .join("b")
        .join("mod.json");
    let profile = serde_json::json!({
        "version": 1,
        "name": "winner",
        "game_root": root.display().to_string(),
        "winners": {"modloader/WinMod/same.txt": "a"},
        "mods": [
            {"id": "a", "enabled": true, "load_order": 100, "config": config_a.display().to_string()},
            {"id": "b", "enabled": true, "load_order": 200, "config": config_b.display().to_string()},
        ]
    });
    fs::write(
        root.join(".sa-mod-manager").join("profiles").join("winner.json"),
        serde_json::to_string_pretty(&profile).expect("serialize profile"),
    )
    .expect("write profile");

    run(
        &root,
        &["prepare-run", "winner", "--game", &root.display().to_string()],
    );
    let copied = fs::read_to_string(root.join("modloader").join("WinMod").join("same.txt"))
        .expect("read copied file");
    assert_eq!(copied, "from-a", "winner override must beat load order");
    let journal = fs::read_to_string(latest_journal(&root)).expect("read journal");
    assert!(journal.contains("skip_winner="));
    let journal_path = latest_journal(&root);
    run(
        &root,
        &[
            "cleanup-run",
            &journal_path.display().to_string(),
            "--game",
            &root.display().to_string(),
        ],
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}
