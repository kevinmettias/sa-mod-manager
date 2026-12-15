//! Targets a run never copies (the game executable, saves, readmes) and how the conflict report marks them.

use std::fs;
use super::harness::*;

/// The three protected targets (exe, save, readme) each source ships.
const SAMPLE_PROTECTED_TARGETS: [(&str, &str, &str, &str); 2] = [
    ("a", "exe-a", "save-a", "readme-a"),
    ("b", "exe-b", "save-b", "readme-b"),
];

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
    let conflicts = report.pointer("/conflicts").and_then(serde_json::Value::as_array).expect("conflicts");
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
    assert!(by_mod.pointer("/mods").and_then(serde_json::Value::as_array).expect("mods").is_empty(), "{by_mod}");
    assert!(by_mod.pointer("/pairs").and_then(serde_json::Value::as_array).expect("pairs").is_empty(), "{by_mod}");

    let diff = run(
        &root,
        &["conflicts", "protected", "--game", game, "--diff", "--json"],
    );
    let diff: serde_json::Value = serde_json::from_slice(&diff.stdout).expect("parse diff");
    assert_eq!(diff.pointer("/conflicts"), Some(&serde_json::json!(3)));
    assert_eq!(diff.pointer("/protected"), Some(&serde_json::json!(2)));
    assert_eq!(diff.pointer("/documentation"), Some(&serde_json::json!(1)));
    assert_eq!(diff.pointer("/without_line_review"), Some(&serde_json::json!(0)));
    assert!(diff.pointer("/entries").and_then(serde_json::Value::as_array).expect("entries").is_empty());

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
    assert_eq!(explained.pointer("/matches/0/protected"), Some(&serde_json::json!("runtime-layer")));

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
    assert_eq!(explained.pointer("/matches/0/documentation"), Some(&serde_json::json!(true)));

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
