//! Line evidence in the conflict diff: text conflicts, identical copies and UTF-8 byte order marks.

use std::fs;
use super::harness::*;

/// The two library sources every conflict fixture builds, by folder name.
const SAMPLE_SOURCE_NAMES: [&str; 2] = ["a", "b"];

#[test]
fn conflicts_diff_reports_lines_for_every_text_conflict()
{
    let root = temp_root("conflict-diff");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &root.display().to_string()]);
    let source_a = root.join("sources").join("a");
    let source_b = root.join("sources").join("b");
    for name in SAMPLE_SOURCE_NAMES
    {
        fs::create_dir_all(root.join("sources").join(name).join("payload")).expect("create source");
    }
    fs::write(
        source_a.join("payload").join("settings.ini"),
        "[GENERAL]\nquality=1\ncolor=red\n",
    )
    .expect("write payload");
    fs::write(
        source_b.join("payload").join("settings.ini"),
        "[GENERAL]\nquality=2\ncolor=blue\n",
    )
    .expect("write payload");
    write_mod_config(&root, "a", &source_a, "modloader/shared", "modloader");
    write_mod_config(&root, "b", &source_b, "modloader/shared", "modloader");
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
        "name": "cdiff",
        "game_root": root.display().to_string(),
        "mods": [
            {"id": "a", "enabled": true, "load_order": 100, "config": config_a.display().to_string()},
            {"id": "b", "enabled": true, "load_order": 200, "config": config_b.display().to_string()},
        ]
    });
    fs::write(
        root.join(".sa-mod-manager").join("profiles").join("cdiff.json"),
        serde_json::to_string_pretty(&profile).expect("serialize profile"),
    )
    .expect("write profile");
    let game = root.to_str().expect("fixture path");

    let output = run(&root, &["conflicts", "cdiff", "--game", game, "--diff", "--json"]);
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse conflict diff");
    assert_eq!(report.pointer("/conflicts"), Some(&serde_json::json!(1)));
    assert_eq!(report.pointer("/with_differences"), Some(&serde_json::json!(1)));
    assert_eq!(report.pointer("/identical"), Some(&serde_json::json!(0)));
    assert_eq!(report.pointer("/without_line_review"), Some(&serde_json::json!(0)));
    let entry = report.pointer("/entries/0").expect("the conflict entry");
    assert_eq!(entry["target"], "modloader/shared/settings.ini");
    assert_eq!(entry["winner"], "b");
    let loser = entry["differences"]
        .as_array()
        .expect("differences list")
        .iter()
        .find(|difference| difference["role"] == "loser")
        .expect("loser difference");
    assert_eq!(loser["mod_id"], "a");
    assert_eq!(loser["comparison"], "text");
    let loser_texts: Vec<&str> = loser["loser_lines"]
        .as_array()
        .expect("loser lines")
        .iter()
        .map(|line| line["text"].as_str().expect("line text"))
        .collect();
    assert!(loser_texts.iter().any(|text| text.contains("quality=1")));

    let output = run(&root, &["conflicts", "cdiff", "--game", game, "--diff"]);
    let printed = String::from_utf8_lossy(&output.stdout);
    assert!(printed.contains("modloader/shared/settings.ini winner=b"));
    assert!(printed.contains("quality=1"));
    assert!(printed.contains("color=red"), "both differences print by default");

    // The text report can cap differences per target; JSON keeps them all.
    let capped = run(
        &root,
        &["conflicts", "cdiff", "--game", game, "--diff", "--lines", "1"],
    );
    let capped = String::from_utf8_lossy(&capped.stdout);
    assert_eq!(capped.matches("override `").count(), 1, "{capped}");
    assert!(capped.contains("1 more difference(s)"), "{capped}");
    let complete = run(
        &root,
        &[
            "conflicts", "cdiff", "--game", game, "--diff", "--lines", "1", "--json",
        ],
    );
    let complete: serde_json::Value =
        serde_json::from_slice(&complete.stdout).expect("parse diff json");
    let complete_loser = complete
        .pointer("/entries/0/differences")
        .and_then(serde_json::Value::as_array)
        .expect("differences")
        .iter()
        .find(|difference| difference["role"] == "loser")
        .expect("loser difference");
    assert_eq!(
        complete_loser["loser_lines"].as_array().expect("lines").len(),
        2,
        "JSON keeps every line regardless of the text cap"
    );
    run_expect_failure(
        &root,
        &["conflicts", "cdiff", "--game", game, "--lines", "1"],
    );
    run_expect_failure(
        &root,
        &["conflicts", "cdiff", "--game", game, "--diff", "--lines", "0"],
    );

    // `explain --diff` can cap its evidence the same way; JSON stays complete.
    let complete = run(
        &root,
        &[
            "explain",
            "modloader/shared/settings.ini",
            "--profile",
            "cdiff",
            "--game",
            game,
            "--diff",
        ],
    );
    let complete = String::from_utf8_lossy(&complete.stdout);
    assert_eq!(complete.matches("override `").count(), 2, "{complete}");
    let capped = run(
        &root,
        &[
            "explain",
            "modloader/shared/settings.ini",
            "--profile",
            "cdiff",
            "--game",
            game,
            "--diff",
            "--lines",
            "1",
        ],
    );
    let capped = String::from_utf8_lossy(&capped.stdout);
    assert_eq!(capped.matches("override `").count(), 1, "{capped}");
    assert!(capped.contains("1 more difference(s)"), "{capped}");
    run_expect_failure(
        &root,
        &[
            "explain",
            "modloader/shared/settings.ini",
            "--profile",
            "cdiff",
            "--game",
            game,
            "--lines",
            "1",
        ],
    );
    run_expect_failure(
        &root,
        &[
            "explain",
            "modloader/shared/settings.ini",
            "--profile",
            "cdiff",
            "--game",
            game,
            "--diff",
            "--lines",
            "0",
        ],
    );

    let output = run(
        &root,
        &["conflicts", "cdiff", "--game", game, "--by-mod", "--json"],
    );
    let summary: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse conflict summary");
    let mods = summary.pointer("/mods").and_then(serde_json::Value::as_array).expect("mod summaries");
    let loser = mods
        .iter()
        .find(|entry| entry["mod_id"] == "a")
        .expect("loser summary");
    assert_eq!(loser["losses"], 1);
    assert_eq!(loser["wins"], 0);
    let winner = mods
        .iter()
        .find(|entry| entry["mod_id"] == "b")
        .expect("winner summary");
    assert_eq!(winner["wins"], 1);
    assert_eq!(winner["losses"], 0);
    let pair = summary.pointer("/pairs/0").expect("the mod pair");
    assert_eq!(pair["winner"], "b");
    assert_eq!(pair["loser"], "a");
    assert_eq!(pair["files"], 1);
    assert_eq!(summary.pointer("/steps/shared"), Some(&serde_json::json!(0)));
    let text = run(&root, &["conflicts", "cdiff", "--game", game, "--by-mod"]);
    let printed = String::from_utf8_lossy(&text.stdout);
    assert!(printed.contains("b: wins 1, loses 0"), "{printed}");
    assert!(
        printed.contains("b lands over a for 1 shared file(s)"),
        "{printed}"
    );

    // Prefer the losing copy: the loser moves after the winner and the pair
    // flips on the next review.
    run(
        &root,
        &["conflict-prefer", "cdiff", "b", "a", "--game", game],
    );
    let flipped_raw = run(
        &root,
        &["conflicts", "cdiff", "--game", game, "--by-mod", "--json"],
    );
    let flipped: serde_json::Value =
        serde_json::from_slice(&flipped_raw.stdout).expect("parse flipped summary");
    assert_eq!(flipped.pointer("/pairs/0/winner"), Some(&serde_json::json!("a")));
    assert_eq!(flipped.pointer("/pairs/0/loser"), Some(&serde_json::json!("b")));
    assert_eq!(flipped.pointer("/pairs/0/files"), Some(&serde_json::json!(1)));
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn conflicts_diff_separates_identical_copies()
{
    let root = temp_root("conflict-identical");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &root.display().to_string()]);
    let source_a = root.join("sources").join("a");
    let source_b = root.join("sources").join("b");
    for name in SAMPLE_SOURCE_NAMES
    {
        let source = root.join("sources").join(name);
        fs::create_dir_all(source.join("payload")).expect("create source");
        fs::write(
            source.join("payload").join("settings.ini"),
            "[GENERAL]\nquality=1\n",
        )
        .expect("write payload");
        fs::write(source.join("payload").join("model.wdr"), b"same-bytes")
            .expect("write payload");
    }
    fs::write(source_a.join("payload").join("other.wdr"), b"from-a")
        .expect("write payload");
    fs::write(source_b.join("payload").join("other.wdr"), b"from-b")
        .expect("write payload");
    write_mod_config(&root, "a", &source_a, "modloader/shared", "modloader");
    write_mod_config(&root, "b", &source_b, "modloader/shared", "modloader");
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
        "name": "same",
        "game_root": root.display().to_string(),
        "mods": [
            {"id": "a", "enabled": true, "load_order": 100, "config": config_a.display().to_string()},
            {"id": "b", "enabled": true, "load_order": 200, "config": config_b.display().to_string()},
        ]
    });
    fs::write(
        root.join(".sa-mod-manager").join("profiles").join("same.json"),
        serde_json::to_string_pretty(&profile).expect("serialize profile"),
    )
    .expect("write profile");
    let game = root.to_str().expect("fixture path");

    let output = run(&root, &["conflicts", "same", "--game", game, "--diff", "--json"]);
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse conflict diff");
    assert_eq!(report.pointer("/conflicts"), Some(&serde_json::json!(3)));
    assert_eq!(report.pointer("/with_differences"), Some(&serde_json::json!(0)));
    assert_eq!(report.pointer("/identical"), Some(&serde_json::json!(2)));
    assert_eq!(report.pointer("/without_line_review"), Some(&serde_json::json!(1)));
    assert!(report.pointer("/entries").and_then(serde_json::Value::as_array).expect("entries").is_empty());

    let output = run(&root, &["conflicts", "same", "--game", game, "--diff"]);
    let printed = String::from_utf8_lossy(&output.stdout);
    assert!(printed.contains("2 byte-identical"));
    assert!(printed.contains("1 without line review"));
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_utf8_bom_does_not_reach_the_conflict_diff()
{
    // Real Windows configs are sometimes saved with a UTF-8 BOM. The line
    // comparison must not treat the mark as part of the first section or key.
    let root = temp_root("conflict-bom");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &root.display().to_string()]);
    let source_a = root.join("sources").join("a");
    let source_b = root.join("sources").join("b");
    fs::create_dir_all(source_a.join("payload")).expect("create source");
    fs::create_dir_all(source_b.join("payload")).expect("create source");
    fs::write(
        source_a.join("payload").join("settings.ini"),
        b"\xef\xbb\xbf[GENERAL]\nQuality=1\n",
    )
    .expect("write payload");
    fs::write(
        source_b.join("payload").join("settings.ini"),
        b"[GENERAL]\nQuality=2\n",
    )
    .expect("write payload");
    write_mod_config(&root, "a", &source_a, "modloader/shared", "modloader");
    write_mod_config(&root, "b", &source_b, "modloader/shared", "modloader");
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
        "name": "bom",
        "game_root": root.display().to_string(),
        "mods": [
            {"id": "a", "enabled": true, "load_order": 100, "config": config_a.display().to_string()},
            {"id": "b", "enabled": true, "load_order": 200, "config": config_b.display().to_string()},
        ]
    });
    fs::write(
        root.join(".sa-mod-manager").join("profiles").join("bom.json"),
        serde_json::to_string_pretty(&profile).expect("serialize profile"),
    )
    .expect("write profile");
    let game = root.to_str().expect("fixture path");

    let printed = run(&root, &["conflicts", "bom", "--game", game, "--diff"]);
    let printed = String::from_utf8_lossy(&printed.stdout);
    assert!(
        printed.contains("override `GENERAL/Quality`"),
        "the BOM must not break section/key pairing: {printed}"
    );
    assert!(
        !printed.contains('\u{feff}'),
        "the mark never reaches the report: {printed}"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}
