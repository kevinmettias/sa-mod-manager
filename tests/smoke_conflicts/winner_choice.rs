//! Which mod wins a contested target: winner claims that disagree and the conflict-prefer command given a reversed pair.

use std::fs;
use super::harness::*;

/// The two copies of one text file whose lines the diff compares.
const SAMPLE_CONFLICT_CONTENTS: [(&str, &str); 2] = [("a", "from-a"), ("b", "from-b")];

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
    assert_eq!(report.pointer("/conflicts"), Some(&serde_json::json!(1)));
    assert_eq!(report.pointer("/with_differences"), Some(&serde_json::json!(0)));
    assert_eq!(report.pointer("/without_line_review"), Some(&serde_json::json!(0)), "not a binary target");
    assert_eq!(report.pointer("/entries").and_then(serde_json::Value::as_array).expect("entries").len(), 0);
    let undecided = report.pointer("/undecided").and_then(serde_json::Value::as_array).expect("undecided list");
    assert_eq!(undecided.len(), 1);
    assert_eq!(report.pointer("/undecided/0/target"), Some(&serde_json::json!("modloader/shared/settings.ini")));
    let claims: Vec<&str> = report
        .pointer("/undecided/0/claims")
        .and_then(serde_json::Value::as_array)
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
    let overrides: Vec<&str> = preflight
        .pointer("/overrides")
        .and_then(serde_json::Value::as_array)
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
    let warnings: Vec<&str> = preflight
        .pointer("/warnings")
        .and_then(serde_json::Value::as_array)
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
    let mods = root.join(".sa-mod-manager").join("mods");
    let mut profile: serde_json::Value = serde_json::from_slice(
        &fs::read(root.join(".sa-mod-manager").join("profiles").join("p.json")).expect("read profile"),
    )
    .expect("parse profile");
    for (index, (name, content)) in SAMPLE_CONFLICT_CONTENTS.into_iter().enumerate()
    {
        let source = root.join("sources").join(name);
        fs::create_dir_all(source.join("payload")).expect("create source");
        fs::write(source.join("payload").join("settings.ini"), content).expect("write payload");
        write_mod_config(&root, name, &source, "modloader/shared", "modloader");
        let config = mods.join(name).join("mod.json").display().to_string();
        profile
            .pointer_mut(&format!("/mods/{index}"))
            .and_then(serde_json::Value::as_object_mut)
            .expect("the mod's entry")
            .insert("config".to_string(), config.into());
    }
    fs::write(root.join(".sa-mod-manager").join("profiles").join("p.json"), profile.to_string()).expect("write profile");

    let output = run(&root, &["conflict-prefer", "p", "a", "b", "--game", &game]);

    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("already"), "{text}");
    assert!(text.contains("b's copies win"), "{text}");
    assert!(text.contains("conflict-prefer p b a"), "the command for the other outcome: {text}");
    fs::remove_dir_all(&root).expect("remove fixture");
}
