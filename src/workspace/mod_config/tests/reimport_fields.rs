//! Re-import keeps the user's fields, options and notes while adopting the fresh analysis.

use super::*;

#[test]
fn reimport_preserves_user_fields_and_root_edits()
{
    let existing = serde_json::json!({
        "version": 1,
        "id": "mod",
        "shape": "cleo-package",
        "review": "approved",
        "enabled": false,
        "custom_field": "keep me",
        "install_roots": [{
            "source": "files/CLEO",
            "target": "CLEO_custom",
            "kind": "cleo",
            "enabled": false,
            "optional": true
        }]
    });
    let generated = serde_json::json!({
        "version": 1,
        "id": "mod",
        "shape": "cleo-package",
        "review": "auto",
        "enabled": true,
        "install_roots": [{
            "source": "files/CLEO",
            "target": "CLEO",
            "kind": "cleo",
            "enabled": true,
            "optional": false
        }],
        "notes": ["fresh analysis"]
    });
    let merging = merge_mod_config(&existing, generated, RootRefresh::Keep);
    let merged = merging.value;
    let notes = merging.notes;
    assert_eq!(merged.get("review").and_then(serde_json::Value::as_str), Some("approved"));
    assert_eq!(merged.get("enabled").and_then(serde_json::Value::as_bool), Some(false));
    assert_eq!(
        merged.get("custom_field").and_then(serde_json::Value::as_str),
        Some("keep me")
    );
    let root = merged.pointer("/install_roots/0").expect("the merged root");
    assert_eq!(root.get("target").and_then(serde_json::Value::as_str), Some("CLEO_custom"));
    assert_eq!(root.get("enabled").and_then(serde_json::Value::as_bool), Some(false));
    assert!(!notes.is_empty(), "preserved changes are reported");
}

#[test]
fn legacy_analysis_notes_are_replaced_on_reimport()
{
    let existing = serde_json::json!({
        "version": 1,
        "id": "mod",
        "notes": [
            "readme dependency 82% [readme.requires] requires (readme.txt:5): dependency requirement: unknown target",
            "keep this hand note"
        ]
    });
    let generated = serde_json::json!({
        "version": 1,
        "id": "mod",
        "notes": ["readme dry-run 97% [dry-run.readme-copy] install preview (readme.txt:5): will auto-propose: a -> b"]
    });
    let merged = merge_mod_config(&existing, generated, RootRefresh::Keep).value;
    let notes: Vec<&str> = merged
        .get("notes")
        .and_then(serde_json::Value::as_array)
        .fixture("notes")
        .iter()
        .filter_map(serde_json::Value::as_str)
        .collect();
    assert!(
        notes.iter().any(|note| note.contains("will auto-propose")),
        "the fresh analysis note is kept: {notes:?}"
    );
    assert!(
        !notes.iter().any(|note| note.contains("stale") || note.contains("unknown target")),
        "a legacy analysis note is dropped: {notes:?}"
    );
    assert!(
        notes.contains(&"keep this hand note"),
        "a hand-written note survives: {notes:?}"
    );
}

#[test]
fn reimport_adopts_new_detected_options_and_keeps_manual_ones()
{
    let existing = serde_json::json!({
        "version": 1,
        "id": "mod",
        "available_options": ["MyHandPickedOption"],
        "install_roots": []
    });
    let generated = serde_json::json!({
        "version": 1,
        "id": "mod",
        "available_options": ["720p", "1080p"],
        "install_roots": []
    });
    let merged = merge_mod_config(&existing, generated, RootRefresh::Keep).value;
    let options = merged
        .get("available_options")
        .and_then(serde_json::Value::as_array)
        .expect("options array");
    assert!(options.contains(&serde_json::json!("720p")));
    assert!(options.contains(&serde_json::json!("MyHandPickedOption")));
}

#[test]
fn reimport_replaces_planner_options_but_keeps_hand_edits()
{
    // The old options still match the planner snapshot, so the fresh
    // detection replaces them and the stale value is dropped.
    let existing = serde_json::json!({
        "version": 1,
        "id": "mod",
        "available_options": ["Old tier"],
        "generated_options": ["Old tier"],
        "install_roots": []
    });
    let generated = serde_json::json!({
        "version": 1,
        "id": "mod",
        "available_options": ["New tier"],
        "install_roots": []
    });
    let merged = merge_mod_config(&existing, generated, RootRefresh::Keep).value;
    assert_eq!(
        merged.get("available_options"),
        Some(&serde_json::json!(["New tier"]))
    );

    // A hand-added option is not in the snapshot, so it is kept.
    let edited = serde_json::json!({
        "version": 1,
        "id": "mod",
        "available_options": ["Old tier", "My pick"],
        "generated_options": ["Old tier"],
        "install_roots": []
    });
    let generated = serde_json::json!({
        "version": 1,
        "id": "mod",
        "available_options": ["New tier"],
        "install_roots": []
    });
    let merged = merge_mod_config(&edited, generated, RootRefresh::Keep).value;
    let options = merged
        .get("available_options")
        .and_then(serde_json::Value::as_array)
        .expect("options array");
    assert!(options.contains(&serde_json::json!("New tier")));
    assert!(options.contains(&serde_json::json!("My pick")));
}

#[test]
fn legacy_notes_without_a_snapshot_are_unioned()
{
    let existing = serde_json::json!({
        "version": 1,
        "id": "mod",
        "notes": ["my hand-written note"],
        "install_roots": []
    });
    let generated = serde_json::json!({
        "version": 1,
        "id": "mod",
        "notes": ["readme insight from analysis"],
        "install_roots": []
    });
    let merged = merge_mod_config(&existing, generated, RootRefresh::Keep).value;
    let notes = merged
        .get("notes")
        .and_then(serde_json::Value::as_array)
        .fixture("notes array");
    assert!(notes.contains(&serde_json::json!("readme insight from analysis")));
    assert!(notes.contains(&serde_json::json!("my hand-written note")));
}

#[test]
fn reimport_drops_stale_analysis_notes_and_keeps_hand_notes()
{
    let existing = serde_json::json!({
        "version": 1,
        "id": "mod",
        "notes": ["fresh analysis", "stale analysis", "my hand-written note"],
        "generated_notes": ["fresh analysis", "stale analysis"],
        "install_roots": []
    });
    let generated = serde_json::json!({
        "version": 1,
        "id": "mod",
        "notes": ["fresh analysis"],
        "install_roots": []
    });
    let merged = merge_mod_config(&existing, generated, RootRefresh::Keep).value;
    let notes = merged
        .get("notes")
        .and_then(serde_json::Value::as_array)
        .fixture("notes array");
    assert!(notes.contains(&serde_json::json!("fresh analysis")));
    assert!(notes.contains(&serde_json::json!("my hand-written note")));
    assert!(
        !notes.contains(&serde_json::json!("stale analysis")),
        "a note the last snapshot produced is replaced by the fresh analysis"
    );
}

#[test]
fn refresh_roots_adopts_fresh_notes_outright()
{
    let existing = serde_json::json!({
        "version": 1,
        "id": "mod",
        "notes": ["analysis", "hand-written"],
        "generated_notes": ["analysis"],
        "install_roots": []
    });
    let generated = serde_json::json!({
        "version": 1,
        "id": "mod",
        "notes": ["fresh analysis"],
        "install_roots": []
    });
    let merged = merge_mod_config(&existing, generated, RootRefresh::Refresh).value;
    assert_eq!(merged.get("notes"), Some(&serde_json::json!(["fresh analysis"])));
}

#[test]
fn review_resets_when_shape_changes()
{
    let existing = serde_json::json!({
        "version": 1,
        "id": "mod",
        "shape": "cleo-package",
        "review": "approved",
        "install_roots": []
    });
    let generated = serde_json::json!({
        "version": 1,
        "id": "mod",
        "shape": "direct-game-tree",
        "review": "needs-review",
        "install_roots": []
    });
    let merging = merge_mod_config(&existing, generated, RootRefresh::Keep);
    let merged = merging.value;
    let notes = merging.notes;
    assert_eq!(
        merged.get("review").and_then(serde_json::Value::as_str),
        Some("needs-review")
    );
    assert!(notes.iter().any(|note| note.contains("shape changed")));
}
