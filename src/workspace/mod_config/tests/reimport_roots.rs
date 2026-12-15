//! Re-import refreshes planner-owned install roots and keeps the user's own roots and root settings.

use super::*;

#[test]
fn reimport_refreshes_planner_owned_roots_but_keeps_hand_edits()
{
    let existing = serde_json::json!({
        "version": 1,
        "id": "mod",
        "install_roots": [
            {"source": "CLEO", "target": "CLEO", "kind": "cleo",
             "enabled": true, "optional": false},
            {"source": "models", "target": "models/custom", "kind": "direct_managed",
             "enabled": true, "optional": false}
        ],
        "generated_roots": [
            {"source": "CLEO", "target": "CLEO", "kind": "cleo"},
            {"source": "models", "target": "models", "kind": "direct_managed"}
        ]
    });
    let generated = serde_json::json!({
        "version": 1,
        "id": "mod",
        "install_roots": [
            {"source": "CLEO", "target": "CLEO/cleo_plugins", "kind": "cleo_plugin"},
            {"source": "models", "target": "models", "kind": "direct_managed"}
        ],
        "generated_roots": [
            {"source": "CLEO", "target": "CLEO/cleo_plugins", "kind": "cleo_plugin"},
            {"source": "models", "target": "models", "kind": "direct_managed"}
        ]
    });
    let merging = merge_mod_config(&existing, generated, RootRefresh::Keep);
    let merged = merging.value;
    let notes = merging.notes;
    assert_eq!(
        merged.pointer("/install_roots/0/target"),
        Some(&serde_json::json!("CLEO/cleo_plugins")),
        "a planner-owned root adopts the corrected routing"
    );
    assert_eq!(
        merged.pointer("/install_roots/1/target"),
        Some(&serde_json::json!("models/custom")),
        "a hand-edited root stays where the user put it"
    );
    assert!(
        notes.iter().any(|note| note.contains("refreshed by the planner")),
        "the refresh is reported"
    );
}

#[test]
fn a_root_the_user_added_survives_a_reimport()
{
    // The UI turns an accepted readme proposal into a root of the mod's
    // config. The planner never generated it, so it is not in the
    // snapshot; a re-import or an update rebuilt the roots from the
    // planner alone and the file the user asked for stopped deploying.
    let existing = serde_json::json!({
        "version": 1,
        "id": "mod",
        "install_roots": [
            {"source": "CLEO", "target": "CLEO", "kind": "cleo",
             "enabled": true, "optional": false},
            {"source": "extras/maps", "target": "data/maps", "kind": "direct_managed",
             "enabled": true, "optional": false}
        ],
        "generated_roots": [
            {"source": "CLEO", "target": "CLEO", "kind": "cleo"}
        ]
    });
    let generated = serde_json::json!({
        "version": 1,
        "id": "mod",
        "install_roots": [
            {"source": "CLEO", "target": "CLEO", "kind": "cleo",
             "enabled": true, "optional": false}
        ],
        "generated_roots": [
            {"source": "CLEO", "target": "CLEO", "kind": "cleo"}
        ]
    });
    let merging = merge_mod_config(&existing, generated.clone(), RootRefresh::Keep);
    let roots = merging
        .value
        .get("install_roots")
        .and_then(serde_json::Value::as_array)
        .fixture("roots")
        .clone();
    // literal: allow: the fixture value is the specimen under judgment
    assert_eq!(roots.len(), 2, "the added root is kept: {roots:?}");
    let added = roots.get(1).fixture("the added root");
    assert_eq!(added.get("source"), Some(&serde_json::json!("extras/maps")));
    assert_eq!(added.get("target"), Some(&serde_json::json!("data/maps")));
    assert!(
        merging.notes.iter().any(|note| note.contains("extras/maps")),
        "keeping it is reported: {:?}",
        merging.notes
    );
    assert_eq!(
        merging
            .value
            .get("generated_roots")
            .and_then(serde_json::Value::as_array)
            .fixture("snapshot")
            .len(),
        1,
        "it stays out of the planner's snapshot, so it stays the user's"
    );

    let refreshed = merge_mod_config(&existing, generated, RootRefresh::Refresh);
    assert_eq!(
        refreshed
            .value
            .get("install_roots")
            .and_then(serde_json::Value::as_array)
            .fixture("roots")
            .len(),
        1,
        "--refresh-roots adopts the planner's set, as its preview says"
    );
}

#[test]
fn a_second_root_from_one_source_does_not_move_the_planners_root()
{
    // Roots were matched by source alone and the last one with a source
    // won, so a root the user added from a folder the planner also
    // deploys was merged into the planner's root: its target replaced
    // the planner's and the planner's own destination was lost.
    let existing = serde_json::json!({
        "version": 1,
        "id": "mod",
        "install_roots": [
            {"source": "data", "target": "data", "kind": "direct_managed",
             "enabled": true, "optional": false},
            {"source": "data", "target": "data/maps", "kind": "direct_managed",
             "enabled": true, "optional": false}
        ],
        "generated_roots": [
            {"source": "data", "target": "data", "kind": "direct_managed"}
        ]
    });
    let generated = serde_json::json!({
        "version": 1,
        "id": "mod",
        "install_roots": [
            {"source": "data", "target": "data", "kind": "direct_managed",
             "enabled": true, "optional": false}
        ],
        "generated_roots": [
            {"source": "data", "target": "data", "kind": "direct_managed"}
        ]
    });
    let merged = merge_mod_config(&existing, generated, RootRefresh::Keep).value;
    let targets: Vec<String> = merged
        .get("install_roots")
        .and_then(serde_json::Value::as_array)
        .fixture("roots")
        .iter()
        .map(|root| root["target"].as_str().fixture("target").to_string())
        .collect();
    assert_eq!(targets, vec!["data".to_string(), "data/maps".to_string()]);
}

#[test]
fn a_root_setting_survives_an_update_that_respells_its_folder()
{
    // The game folder ignores case, and so does a profile's root
    // override; the config's own root settings were matched by exact
    // spelling, so a release that ships `Cleo` where the last one had
    // `CLEO` turned a root the user had switched off back on.
    let existing = serde_json::json!({
        "version": 1,
        "id": "mod",
        "install_roots": [
            {"source": "CLEO", "target": "CLEO", "kind": "cleo",
             "enabled": false, "optional": false}
        ],
        "generated_roots": [
            {"source": "CLEO", "target": "CLEO", "kind": "cleo"}
        ]
    });
    let generated = serde_json::json!({
        "version": 1,
        "id": "mod",
        "install_roots": [
            {"source": "Cleo", "target": "Cleo", "kind": "cleo",
             "enabled": true, "optional": false}
        ],
        "generated_roots": [
            {"source": "Cleo", "target": "Cleo", "kind": "cleo"}
        ]
    });
    let merged = merge_mod_config(&existing, generated, RootRefresh::Keep).value;
    let roots = merged
        .get("install_roots")
        .and_then(serde_json::Value::as_array)
        .fixture("roots");
    assert_eq!(roots.len(), 1, "one root, not the old spelling beside the new: {roots:?}");
    let root = roots.first().fixture("one root");
    assert_eq!(root.get("source"), Some(&serde_json::json!("Cleo")), "the source is spelled as the package has it");
    assert_eq!(root.get("enabled"), Some(&serde_json::json!(false)), "the user's choice carries over");
}

#[test]
fn a_root_split_into_parts_keeps_the_users_choice_for_it()
{
    // A whole-package ModLoader root (`.`) that enclosed a separately
    // routed folder is now planned as its parts (`models`). The user had
    // switched the package root off; its parts matched no previous root,
    // so a re-import switched that content back on.
    let existing = serde_json::json!({
        "version": 1,
        "id": "mod",
        "install_roots": [
            {"source": ".", "target": "modloader/mod", "kind": "modloader",
             "enabled": false, "optional": false},
            {"source": "CLEO", "target": "CLEO", "kind": "cleo",
             "enabled": true, "optional": false}
        ],
        "generated_roots": [
            {"source": ".", "target": "modloader/mod", "kind": "modloader"},
            {"source": "CLEO", "target": "CLEO", "kind": "cleo"}
        ]
    });
    let generated = serde_json::json!({
        "version": 1,
        "id": "mod",
        "install_roots": [
            {"source": "models", "target": "modloader/mod/models", "kind": "modloader",
             "enabled": true, "optional": false},
            {"source": "CLEO", "target": "CLEO", "kind": "cleo",
             "enabled": true, "optional": false}
        ],
        "generated_roots": [
            {"source": "models", "target": "modloader/mod/models", "kind": "modloader"},
            {"source": "CLEO", "target": "CLEO", "kind": "cleo"}
        ]
    });
    let merged = merge_mod_config(&existing, generated, RootRefresh::Keep).value;
    let roots = merged
        .get("install_roots")
        .and_then(serde_json::Value::as_array)
        .fixture("roots");
    let models = roots
        .iter()
        .find(|root| root["source"] == serde_json::json!("models"))
        .fixture("the models part");
    assert_eq!(models["enabled"], serde_json::json!(false), "the part stays switched off");
    let cleo = roots
        .iter()
        .find(|root| root["source"] == serde_json::json!("CLEO"))
        .fixture("the CLEO root");
    assert_eq!(cleo["enabled"], serde_json::json!(true), "a root of its own keeps its own choice");
}
