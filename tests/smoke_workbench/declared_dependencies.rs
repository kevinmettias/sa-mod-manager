//! Declared mod dependencies: reported, satisfied, and blocking a run.

use std::fs;
use super::*;

#[test]
fn declared_dependencies_are_reported_satisfied_and_block_a_run()
{
    let root = temp_root("declared-deps");
    write_declared_mod(&root, "app", "app", &["librarymod", "absentmod"]);
    write_declared_mod(&root, "library", "librarymod", &[]);
    let profiles = root.join(".sa-mod-manager").join("profiles");
    fs::create_dir_all(&profiles).expect("create profiles");
    let config = |id: &str| {
        root.join(".sa-mod-manager")
            .join("mods")
            .join(id)
            .join("mod.json")
            .display()
            .to_string()
    };
    let document = serde_json::json!({
        "version": 1,
        "name": "declared",
        "game_root": root.display().to_string(),
        "mods": [
            {"id": "app", "enabled": true, "load_order": 0, "config": config("app")},
            {"id": "library", "enabled": false, "load_order": 1, "config": config("library")},
        ]
    });
    fs::write(
        profiles.join("declared.json"),
        serde_json::to_string_pretty(&document).expect("serialize profile"),
    )
    .expect("write profile");

    let output = run(
        &root,
        &[
            "deps",
            "--game",
            root.to_str().expect("fixture path"),
            "--profile",
            "declared",
            "--declared",
            "--json",
        ],
    );
    let requirements: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse declared requirements");
    let status = |dependency: &str| {
        requirements
            .as_array()
            .expect("requirements array")
            .iter()
            .find(|requirement| requirement["dependency"] == dependency)
            .map(|requirement| requirement["status"].as_str().expect("status").to_string())
            .expect("requirement is listed")
    };
    assert_eq!(status("librarymod"), "available");
    assert_eq!(status("absentmod"), "missing");

    let output = run(
        &root,
        &[
            "deps",
            "--game",
            root.to_str().expect("fixture path"),
            "--profile",
            "declared",
            "--satisfy",
            "--json",
        ],
    );
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse satisfy report");
    assert_eq!(
        report.get("enabled").and_then(serde_json::Value::as_array).map(Vec::len),
        Some(1)
    );
    assert_eq!(report.pointer("/enabled/0/provider"), Some(&serde_json::json!("library")));

    // The remaining unsatisfied requirement blocks a run and names the evidence.
    let failed = run_expect_failure(
        &root,
        &[
            "prepare-run",
            "declared",
            "--game",
            root.to_str().expect("fixture path"),
        ],
    );
    let message = format!(
        "{}{}",
        String::from_utf8_lossy(&failed.stdout),
        String::from_utf8_lossy(&failed.stderr)
    );
    assert!(message.contains("declares required dependency `absentmod`"));
    assert!(!message.contains("provided by imported mod `library`"));
    fs::remove_dir_all(&root).expect("remove fixture");
}
