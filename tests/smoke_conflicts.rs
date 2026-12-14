//! Conflict-diff smoke tests: the profile-wide line evidence for text
//! conflicts, including identical copies and undecided winner claims.

mod harness;

use std::fs;

use harness::*;

/// The two library sources every conflict fixture builds, by folder name.
const SAMPLE_SOURCE_NAMES: [&str; 2] = ["a", "b"];
/// The two copies of one text file whose lines the diff compares.
const SAMPLE_CONFLICT_CONTENTS: [(&str, &str); 2] = [("a", "from-a"), ("b", "from-b")];
/// The three protected targets (exe, save, readme) each source ships.
const SAMPLE_PROTECTED_TARGETS: [(&str, &str, &str, &str); 2] = [
    ("a", "exe-a", "save-a", "readme-a"),
    ("b", "exe-b", "save-b", "readme-b"),
];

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
    assert_eq!(report["conflicts"], 1);
    assert_eq!(report["with_differences"], 1);
    assert_eq!(report["identical"], 0);
    assert_eq!(report["without_line_review"], 0);
    let entry = &report["entries"][0];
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
    let complete_loser = complete["entries"][0]["differences"]
        .as_array()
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
    let mods = summary["mods"].as_array().expect("mod summaries");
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
    let pair = &summary["pairs"][0];
    assert_eq!(pair["winner"], "b");
    assert_eq!(pair["loser"], "a");
    assert_eq!(pair["files"], 1);
    assert_eq!(summary["steps"]["shared"], 0);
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
    assert_eq!(flipped["pairs"][0]["winner"], "a");
    assert_eq!(flipped["pairs"][0]["loser"], "b");
    assert_eq!(flipped["pairs"][0]["files"], 1);
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn conflicts_diff_names_a_target_whose_winner_claims_disagree()
{
    // Two winner patterns naming different mods for one target suppress every
    // copy, so the target has no winner to compare. The diff must report it as
    // undecided (and preflight must block) instead of calling it binary.
    let root = temp_root("conflict-undecided");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &root.display().to_string()]);
    let source_a = root.join("sources").join("a");
    let source_b = root.join("sources").join("b");
    for (name, content) in SAMPLE_CONFLICT_CONTENTS
    {
        let source = root.join("sources").join(name);
        fs::create_dir_all(source.join("payload")).expect("create source");
        fs::write(source.join("payload").join("settings.ini"), content).expect("write payload");
    }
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
        "name": "undecided",
        "game_root": root.display().to_string(),
        "winners": {
            "modloader/shared/*": "a",
            "modloader/shared/settings.ini": "b"
        },
        "mods": [
            {"id": "a", "enabled": true, "load_order": 100, "config": config_a.display().to_string()},
            {"id": "b", "enabled": true, "load_order": 200, "config": config_b.display().to_string()},
        ]
    });
    fs::write(
        root.join(".sa-mod-manager").join("profiles").join("undecided.json"),
        serde_json::to_string_pretty(&profile).expect("serialize profile"),
    )
    .expect("write profile");
    let game = root.to_str().expect("fixture path");

    let output = run(
        &root,
        &["conflicts", "undecided", "--game", game, "--diff", "--json"],
    );
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse conflict diff");
    assert_eq!(report["conflicts"], 1);
    assert_eq!(report["with_differences"], 0);
    assert_eq!(report["without_line_review"], 0, "not a binary target");
    assert_eq!(report["entries"].as_array().expect("entries").len(), 0);
    let undecided = report["undecided"].as_array().expect("undecided list");
    assert_eq!(undecided.len(), 1);
    assert_eq!(undecided[0]["target"], "modloader/shared/settings.ini");
    let claims: Vec<&str> = undecided[0]["claims"]
        .as_array()
        .expect("claims")
        .iter()
        .filter_map(|claim| claim.as_str())
        .collect();
    assert!(claims.contains(&"a") && claims.contains(&"b"), "{claims:?}");

    let text = run(&root, &["conflicts", "undecided", "--game", game, "--diff"]);
    let printed = String::from_utf8_lossy(&text.stdout);
    assert!(printed.contains("1 undecided"), "{printed}");
    assert!(
        printed.contains("modloader/shared/settings.ini") && printed.contains("winner claims"),
        "{printed}"
    );

    let preflight = run(
        &root,
        &["preflight", "undecided", "--game", game, "--json", "--force"],
    );
    let preflight: serde_json::Value =
        serde_json::from_slice(&preflight.stdout).expect("parse preflight");
    let overrides: Vec<&str> = preflight["overrides"]
        .as_array()
        .expect("overrides")
        .iter()
        .filter_map(|override_line| override_line.as_str())
        .collect();
    assert!(
        overrides
            .iter()
            .any(|override_line| override_line.contains("winner patterns disagree")),
        "{overrides:?}"
    );
    let warnings: Vec<&str> = preflight["warnings"]
        .as_array()
        .expect("warnings")
        .iter()
        .filter_map(|warning| warning.as_str())
        .collect();
    assert!(
        warnings
            .iter()
            .any(|warning| warning.contains("(winner undecided)")),
        "{warnings:?}"
    );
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
    assert_eq!(report["conflicts"], 3);
    assert_eq!(report["with_differences"], 0);
    assert_eq!(report["identical"], 2);
    assert_eq!(report["without_line_review"], 1);
    assert!(report["entries"].as_array().expect("entries").is_empty());

    let output = run(&root, &["conflicts", "same", "--game", game, "--diff"]);
    let printed = String::from_utf8_lossy(&output.stdout);
    assert!(printed.contains("2 byte-identical"));
    assert!(printed.contains("1 without line review"));
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn conflicts_label_protected_targets_a_run_never_copies()
{
    // Two mods shipping the game executable, a save file and a readme share
    // targets; a run refuses the first two (copy-time guard) and the readme is
    // documentation. All three must be labelled, not reported as overwrites.
    let root = temp_root("conflict-protected");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &root.display().to_string()]);
    let source_a = root.join("sources").join("a");
    let source_b = root.join("sources").join("b");
    for (name, exe, save, readme) in SAMPLE_PROTECTED_TARGETS
    {
        let source = root.join("sources").join(name);
        fs::create_dir_all(source.join("payload")).expect("create source");
        fs::write(source.join("payload").join("gta_sa.exe"), exe).expect("write payload");
        fs::write(source.join("payload").join("GTASAsf1.b"), save).expect("write payload");
        fs::write(source.join("payload").join("readme.txt"), readme).expect("write payload");
    }
    write_mod_config(&root, "a", &source_a, ".", "direct");
    write_mod_config(&root, "b", &source_b, ".", "direct");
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
        "name": "protected",
        "game_root": root.display().to_string(),
        "mods": [
            {"id": "a", "enabled": true, "load_order": 100, "config": config_a.display().to_string()},
            {"id": "b", "enabled": true, "load_order": 200, "config": config_b.display().to_string()},
        ]
    });
    fs::write(
        root.join(".sa-mod-manager").join("profiles").join("protected.json"),
        serde_json::to_string_pretty(&profile).expect("serialize profile"),
    )
    .expect("write profile");
    let game = root.to_str().expect("fixture path");

    let output = run(&root, &["conflicts", "protected", "--game", game, "--json"]);
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse conflicts");
    let conflicts = report["conflicts"].as_array().expect("conflicts");
    assert_eq!(conflicts.len(), 3);
    let exe = conflicts
        .iter()
        .find(|conflict| conflict["target"] == "gta_sa.exe")
        .expect("executable conflict");
    assert_eq!(exe["protected"], "runtime-layer");
    let save = conflicts
        .iter()
        .find(|conflict| conflict["target"] == "GTASAsf1.b")
        .expect("save conflict");
    assert_eq!(save["protected"], "save");
    let readme = conflicts
        .iter()
        .find(|conflict| conflict["target"] == "readme.txt")
        .expect("readme conflict");
    assert_eq!(readme["documentation"], true);

    let text = run(&root, &["conflicts", "protected", "--game", game]);
    let printed = String::from_utf8_lossy(&text.stdout);
    assert!(
        printed.contains("0 file conflict(s) (2 protected, 1 documentation-only)"),
        "{printed}"
    );
    assert!(printed.contains("[protected: runtime-layer"), "{printed}");
    assert!(
        printed.contains("[documentation-only; no functional effect]"),
        "{printed}"
    );

    // No load-order move can flip a protected target, so the by-mod view is empty.
    let by_mod = run(
        &root,
        &["conflicts", "protected", "--game", game, "--by-mod", "--json"],
    );
    let by_mod: serde_json::Value = serde_json::from_slice(&by_mod.stdout).expect("parse by-mod");
    assert!(by_mod["mods"].as_array().expect("mods").is_empty(), "{by_mod}");
    assert!(by_mod["pairs"].as_array().expect("pairs").is_empty(), "{by_mod}");

    let diff = run(
        &root,
        &["conflicts", "protected", "--game", game, "--diff", "--json"],
    );
    let diff: serde_json::Value = serde_json::from_slice(&diff.stdout).expect("parse diff");
    assert_eq!(diff["conflicts"], 3);
    assert_eq!(diff["protected"], 2);
    assert_eq!(diff["documentation"], 1);
    assert_eq!(diff["without_line_review"], 0);
    assert!(diff["entries"].as_array().expect("entries").is_empty());

    let explained = run(
        &root,
        &[
            "explain",
            "gta_sa.exe",
            "--profile",
            "protected",
            "--game",
            game,
            "--json",
        ],
    );
    let explained: serde_json::Value =
        serde_json::from_slice(&explained.stdout).expect("parse explanation");
    assert_eq!(explained["matches"][0]["protected"], "runtime-layer");

    let explained = run(
        &root,
        &["explain", "gta_sa.exe", "--profile", "protected", "--game", game],
    );
    let printed = String::from_utf8_lossy(&explained.stdout);
    assert!(
        printed.contains("protected=runtime-layer (a run never copies it)"),
        "{printed}"
    );

    let explained = run(
        &root,
        &[
            "explain",
            "readme.txt",
            "--profile",
            "protected",
            "--game",
            game,
            "--json",
        ],
    );
    let explained: serde_json::Value =
        serde_json::from_slice(&explained.stdout).expect("parse readme explanation");
    assert_eq!(explained["matches"][0]["documentation"], true);

    let explained = run(
        &root,
        &["explain", "readme.txt", "--profile", "protected", "--game", game],
    );
    let printed = String::from_utf8_lossy(&explained.stdout);
    assert!(printed.contains("documentation-only"), "{printed}");

    let preflight = run(
        &root,
        &["preflight", "protected", "--game", game, "--json", "--force"],
    );
    let preflight: serde_json::Value =
        serde_json::from_slice(&preflight.stdout).expect("parse preflight");
    let warnings: Vec<&str> = preflight["warnings"]
        .as_array()
        .expect("warnings")
        .iter()
        .filter_map(|warning| warning.as_str())
        .collect();
    assert!(
        warnings
            .iter()
            .any(|warning| warning.contains("never copies")),
        "protected targets are named: {warnings:?}"
    );
    assert!(
        !warnings
            .iter()
            .any(|warning| warning.contains("shared by more than one mod")),
        "nothing copiable is shared: {warnings:?}"
    );
    assert!(
        !warnings.iter().any(|warning| warning.contains("readme.txt")),
        "a documentation collision is not an overwrite warning: {warnings:?}"
    );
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

/// Two ModLoader mods that both replace a model sit in their own sandbox
/// folders, so their copies never share a path: `conflicts` said "no file
/// conflicts" though ModLoader loads only one of them. The ModLoader asset
/// conflict is listed with the winner the run's own priorities pick.
#[test]
fn conflicts_lists_a_model_two_modloader_folders_both_replace()
{
    let root = temp_root("modloader-asset-conflict");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let mut mods = Vec::new();
    for (load_order, id) in ["cara", "carb"].into_iter().enumerate()
    {
        let source = root.join("sources").join(id);
        make_payload(&source, "infernus.dff");
        write_mod_config(&root, id, &source, &format!("modloader/{id}"), "modloader");
        let config = root.join(".sa-mod-manager").join("mods").join(id).join("mod.json");
        mods.push(serde_json::json!({
            "id": id, "enabled": true, "load_order": load_order, "config": config.display().to_string(),
        }));
    }
    let profiles = root.join(".sa-mod-manager").join("profiles");
    fs::create_dir_all(&profiles).expect("create profiles");
    let profile = serde_json::json!({"version": 1, "name": "cars", "mods": mods});
    fs::write(profiles.join("cars.json"), profile.to_string()).expect("write profile");
    let game = root.display().to_string();

    let text = run(&root, &["conflicts", "cars", "--game", &game]);
    let text = String::from_utf8_lossy(&text.stdout);
    assert!(
        text.lines().any(|line| line.trim_start().starts_with("infernus.dff -> winner carb")),
        "the later mod's folder wins the model: {text}"
    );
    let json = run(&root, &["conflicts", "cars", "--json", "--game", &game]);
    let document: serde_json::Value = serde_json::from_slice(&json.stdout).expect("parse conflicts json");
    assert_eq!(document["modloader_conflicts"][0]["asset"], "infernus.dff", "{document}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// A file the profile hides from ModLoader (`profile-ignore`, written to the
/// profile's `IgnoreFiles` by a run) loads from no mod folder: the game keeps
/// its own copy. `conflicts` still named a mod as its winner. The profile's
/// entries are globs, as ModLoader reads them.
#[test]
fn conflicts_leaves_out_a_model_the_profile_hides_from_modloader()
{
    let root = temp_root("modloader-ignored-conflict");
    write_car_profile(&root, &["infernus.dff", "infernus.txd", "cheetah.dff"], &["infernus.dff", "*.txd"]);
    let game = root.display().to_string();

    let json = run(&root, &["conflicts", "cars", "--json", "--game", &game]);
    let document: serde_json::Value = serde_json::from_slice(&json.stdout).expect("parse conflicts json");
    let assets: Vec<&str> = document["modloader_conflicts"]
        .as_array()
        .expect("modloader conflicts")
        .iter()
        .filter_map(|conflict| conflict["asset"].as_str())
        .collect();
    assert_eq!(assets, vec!["cheetah.dff"], "only the model ModLoader still loads from a mod: {document}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// `explain` listed each ModLoader copy as the winner of its own sandbox path
/// (`modloader/cara/infernus.txd winner=cara`), and never which folder the
/// game loads the asset from, or that the profile hides it from ModLoader.
#[test]
fn explain_names_the_folder_modloader_loads_an_asset_from()
{
    let root = temp_root("explain-modloader-winner");
    write_car_profile(&root, &["infernus.dff", "infernus.txd"], &["infernus.dff"]);
    let game = root.display().to_string();

    let json = run(&root, &["explain", "infernus.txd", "--profile", "cars", "--json", "--game", &game]);
    let document: serde_json::Value = serde_json::from_slice(&json.stdout).expect("parse explain json");
    assert_eq!(document["modloader_conflicts"][0]["asset"], "infernus.txd", "{document}");
    assert_eq!(document["modloader_conflicts"][0]["contenders"][0]["folder"], "carb", "{document}");
    let text = run(&root, &["explain", "infernus.txd", "--profile", "cars", "--game", &game]);
    let text = String::from_utf8_lossy(&text.stdout);
    assert!(text.contains("ModLoader loads infernus.txd from carb"), "{text}");
    let ignored = run(&root, &["explain", "infernus.dff", "--profile", "cars", "--json", "--game", &game]);
    let document: serde_json::Value = serde_json::from_slice(&ignored.stdout).expect("parse explain json");
    assert_eq!(document["modloader_ignored"], serde_json::json!(["infernus.dff"]), "{document}");
    assert!(document.get("modloader_conflicts").is_none(), "no folder loads it: {document}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// ModLoader writes modloader.ini in the system code page. A Russian install's
/// Cyrillic folder names made the file invalid UTF-8, and every report read it
/// as empty: the files the player's own ModLoader profile ignores were still
/// named as conflicts with a winner.
#[test]
fn conflicts_reads_a_code_page_modloader_ini()
{
    let root = temp_root("modloader-code-page-ini");
    write_car_profile(&root, &["infernus.dff", "infernus.txd"], &[]);
    let modloader = root.join("modloader");
    fs::create_dir_all(&modloader).expect("create modloader");
    let mut ini: Vec<u8> = b"[Folder.Config]\r\nProfile = Mine\r\n\r\n[Profiles.Mine.IgnoreFiles]\r\ninfernus.dff\r\n\r\n[Profiles.Mine.Priority]\r\n".to_vec();
    // A Cyrillic folder name as CP1251 writes it.
    ini.extend([0xCC, 0xEE, 0xE9, b' ', 0xEC, 0xEE, 0xE4]);
    ini.extend(b" = 80\r\n");
    fs::write(modloader.join("modloader.ini"), &ini).expect("write ini");
    let game = root.display().to_string();

    let json = run(&root, &["conflicts", "cars", "--json", "--game", &game]);
    let document: serde_json::Value = serde_json::from_slice(&json.stdout).expect("parse conflicts json");
    let assets: Vec<&str> = document["modloader_conflicts"]
        .as_array()
        .expect("modloader conflicts")
        .iter()
        .filter_map(|conflict| conflict["asset"].as_str())
        .collect();
    assert_eq!(assets, vec!["infernus.txd"], "the player's profile ignores infernus.dff: {document}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// A profile `cars` of two ModLoader mods, `cara` then `carb`, that each ship
/// `files`, with the profile's own `IgnoreFiles` entries.
fn write_car_profile(root: &std::path::Path, files: &[&str], ignore_files: &[&str])
{
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let mut mods = Vec::new();
    for (load_order, id) in ["cara", "carb"].into_iter().enumerate()
    {
        let source = root.join("sources").join(id);
        for name in files
        {
            make_payload(&source, name);
        }
        write_mod_config(root, id, &source, &format!("modloader/{id}"), "modloader");
        let config = root.join(".sa-mod-manager").join("mods").join(id).join("mod.json");
        mods.push(serde_json::json!({
            "id": id, "enabled": true, "load_order": load_order, "config": config.display().to_string(),
        }));
    }
    let profiles = root.join(".sa-mod-manager").join("profiles");
    fs::create_dir_all(&profiles).expect("create profiles");
    let profile = serde_json::json!({
        "version": 1, "name": "cars", "mods": mods, "ignore_files": ignore_files,
    });
    fs::write(profiles.join("cars.json"), profile.to_string()).expect("write profile");
}

#[test]
fn conflict_prefer_given_the_pair_reversed_says_nothing_changed_hands()
{
    // `conflict-prefer <profile> <winner> <loser>` makes the pair's current
    // loser win. Given the pair the other way round (the named "loser"
    // already loads last), it answered "b now loads after a" as if it had
    // moved something, and the mod the user meant to prefer still lost.
    let root = temp_root("conflict_prefer_reversed");
    let game = root.display().to_string();
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &game]);
    write_two_mod_profile(&root, "p", "a", "b");

    let output = run(&root, &["conflict-prefer", "p", "a", "b", "--game", &game]);

    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("already"), "{text}");
    assert!(text.contains("conflict-prefer p b a"), "the command for the other outcome: {text}");
    fs::remove_dir_all(&root).expect("remove fixture");
}
