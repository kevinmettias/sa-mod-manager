//! Conflicts between mods that apply the same external-tool step or write the same in-archive target.

use std::fs;
use serde_json::Value;
use super::*;

/// Two mods that would both apply the same external-tool step are reported by
/// `conflicts --json` as one shared path with both providers (F61).
#[test]
fn conflicts_json_reports_shared_external_tool_steps()
{
    let root = temp_root("step-collisions");
    fs::write(root.join("GTA5.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let state = root.join(".sa-mod-manager");
    let mut configs = Vec::new();
    for id in conflicts_json_reports_shared_external_tool_steps_cases()
    {
        let dir = state.join("mods").join(id);
        fs::create_dir_all(&dir).expect("create mod dir");
        let config_path = dir.join("mod.json");
        let document = serde_json::json!({
            "version": 1,
            "id": id,
            "package": "x",
            "enabled": true,
            "install_roots": [],
            "manual_payloads": [{
                "path": "update/update.rpf/common/data/vehicles.meta",
                "tool": "OpenIV",
                "reason": "game archive content must be inserted with OpenIV",
            }]
        });
        fs::write(
            &config_path,
            serde_json::to_string_pretty(&document).expect("serialize config"),
        )
        .expect("write config");
        configs.push(config_path);
    }
    let [first, second] = configs.as_slice() else
    {
        panic!("expected two mod configs, got {configs:?}");
    };
    let profile = serde_json::json!({
        "version": 1,
        "name": "steps",
        "game_root": root.display().to_string(),
        "mods": [
            {"id": "first", "enabled": true, "load_order": 100, "config": first.display().to_string()},
            {"id": "second", "enabled": true, "load_order": 200, "config": second.display().to_string()},
        ]
    });
    fs::write(
        state.join("profiles").join("steps.json"),
        serde_json::to_string_pretty(&profile).expect("serialize profile"),
    )
    .expect("write profile");

    let output = run(&root, &["conflicts", "steps", "--game", &game, "--json"]);
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse conflicts report");
    assert_eq!(
        report.get("conflicts").and_then(Value::as_array).expect("conflicts").len(),
        0
    );
    let collisions = report
        .get("manual_step_collisions")
        .and_then(Value::as_array)
        .expect("manual step collisions");
    assert_eq!(collisions.len(), 1);
    let collision = collisions.first().expect("one step collision");
    assert_eq!(
        collision.get("path").and_then(Value::as_str),
        Some("update/update.rpf/common/data/vehicles.meta")
    );
    let providers: Vec<&str> = collision
        .get("providers")
        .and_then(Value::as_array)
        .expect("providers")
        .iter()
        .filter_map(|provider| provider.as_str())
        .collect();
    assert_eq!(providers, vec!["first", "second"]);
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// Cases for `conflicts_json_reports_shared_external_tool_steps`, declared apart from the logic that reads them.
pub(super) fn conflicts_json_reports_shared_external_tool_steps_cases() -> Vec<&'static str>
{
    return vec!["first", "second"];
}

/// Two different OpenIV packages that write the same in-archive file are
/// reported as one shared external-tool target, even though their package
/// paths differ (so the same-path collision check does not fire).
#[test]
fn conflicts_json_reports_shared_external_tool_targets()
{
    let root = temp_root("step-targets");
    fs::write(root.join("GTA5.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let state = root.join(".sa-mod-manager");
    let mut configs = Vec::new();
    for (id, file, destination) in conflicts_json_reports_shared_external_tool_targets_cases()
    {
        let source = root.join("sources").join(id);
        fs::create_dir_all(&source).expect("create source");
        let package = source.join(file);
        let bs = char::from(92);
        let assembly = format!(
            "<package version=\"2.0\"><content><archive path=\"update{bs}update.rpf\"><add source=\"x.meta\">{bs}common{bs}data{bs}ai{bs}{destination}.meta</add></archive></content></package>"
        );
        write_zip(&package, &[("assembly.xml", assembly.as_bytes())]);
        let dir = state.join("mods").join(id);
        fs::create_dir_all(&dir).expect("create mod dir");
        let config_path = dir.join("mod.json");
        let document = serde_json::json!({
            "version": 1,
            "id": id,
            "package": package.display().to_string(),
            "source_root": source.display().to_string(),
            "enabled": true,
            "install_roots": [],
            "manual_payloads": [{
                "path": file,
                "tool": "OpenIV",
                "reason": "OpenIV package (.oiv); apply it in OpenIV, not as loose files",
            }]
        });
        fs::write(
            &config_path,
            serde_json::to_string_pretty(&document).expect("serialize config"),
        )
        .expect("write config");
        configs.push(config_path);
    }
    let [alpha, beta, gamma, delta] = configs.as_slice() else
    {
        panic!("expected four mod configs, got {configs:?}");
    };
    let profile = serde_json::json!({
        "version": 1,
        "name": "targets",
        "game_root": root.display().to_string(),
        "mods": [
            {"id": "alpha", "enabled": true, "load_order": 100, "config": alpha.display().to_string()},
            {"id": "beta", "enabled": true, "load_order": 200, "config": beta.display().to_string()},
            {"id": "gamma", "enabled": true, "load_order": 300, "config": gamma.display().to_string()},
            {"id": "delta", "enabled": true, "load_order": 400, "config": delta.display().to_string()},
        ]
    });
    fs::write(
        state.join("profiles").join("targets.json"),
        serde_json::to_string_pretty(&profile).expect("serialize profile"),
    )
    .expect("write profile");

    let output = run(&root, &["conflicts", "targets", "--game", &game, "--json"]);
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse conflicts report");
    assert_eq!(
        report
            .get("manual_step_collisions")
            .and_then(Value::as_array)
            .expect("step collisions")
            .len(),
        0,
        "the package paths differ, so only the target collides"
    );
    let targets = report
        .get("manual_step_targets")
        .and_then(Value::as_array)
        .expect("manual step targets");
    assert_eq!(targets.len(), 1);
    let shared = targets.first().expect("one shared target");
    assert_eq!(
        shared.get("target").and_then(Value::as_str),
        Some("update/update.rpf::common/data/ai/weapons.meta")
    );
    let providers: Vec<&str> = shared
        .get("providers")
        .and_then(Value::as_array)
        .expect("providers")
        .iter()
        .filter_map(|provider| provider.as_str())
        .collect();
    assert_eq!(providers, vec!["alpha", "beta"]);

    // The per-mod view includes the external-tool half, so a profile with no
    // copied-file conflicts does not read as conflict-free.
    let summary = run(
        &root,
        &["conflicts", "targets", "--game", &game, "--by-mod", "--json"],
    );
    let summary: serde_json::Value =
        serde_json::from_slice(&summary.stdout).expect("parse per-mod summary");
    assert_eq!(summary.pointer("/steps/shared").and_then(Value::as_u64), Some(1));
    assert_eq!(summary.pointer("/steps/decided").and_then(Value::as_u64), Some(0));
    assert_eq!(summary.pointer("/steps/undecided").and_then(Value::as_u64), Some(1));
    assert_eq!(
        summary.pointer("/steps/suggested_providers/0/mod_id").and_then(Value::as_str),
        Some("beta")
    );
    assert_eq!(
        summary.pointer("/steps/suggested_providers/0/targets").and_then(Value::as_u64),
        Some(1)
    );

    let text = run(&root, &["conflicts", "targets", "--game", &game]);
    let printed = String::from_utf8_lossy(&text.stdout);
    assert!(
        printed.contains("1 external-tool target(s) are written by more than one mod"),
        "{printed}"
    );

    let info = run(&root, &["mod", "info", "alpha", "--game", &game, "--json"]);
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    let step_targets = info
        .get("step_targets")
        .and_then(Value::as_array)
        .expect("step targets in mod info");
    assert_eq!(step_targets.len(), 1);
    let step_target = step_targets.first().expect("one step target");
    assert_eq!(step_target.get("file").and_then(Value::as_str), Some("alpha.oiv"));
    assert_eq!(
        step_target.get("destination").and_then(Value::as_str),
        Some("common/data/ai/weapons.meta")
    );

    // explain resolves an external-tool target instead of saying nothing
    // matched, showing the mods that write it.
    let explained = run(
        &root,
        &[
            "explain",
            "weapons.meta",
            "--profile",
            "targets",
            "--game",
            &game,
            "--json",
        ],
    );
    let explained: serde_json::Value =
        serde_json::from_slice(&explained.stdout).expect("parse explanation");
    let external = explained
        .get("external_matches")
        .and_then(Value::as_array)
        .expect("external matches");
    assert_eq!(external.len(), 1);
    let providers: Vec<&str> = external
        .first()
        .and_then(|matched| matched.get("providers"))
        .and_then(Value::as_array)
        .expect("providers")
        .iter()
        .filter_map(|provider| provider.as_str())
        .collect();
    assert_eq!(providers, vec!["alpha", "beta"]);
    let explained = run(
        &root,
        &[
            "explain",
            "pedmaterials.meta",
            "--profile",
            "targets",
            "--game",
            &game,
            "--json",
        ],
    );
    let explained: serde_json::Value =
        serde_json::from_slice(&explained.stdout).expect("parse explanation");
    assert_eq!(
        explained.pointer("/external_matches/0/providers/0").and_then(Value::as_str),
        Some("delta")
    );

    // The complete inventory also lists targets only one mod writes.
    let external = run(
        &root,
        &["assets", "targets", "--game", &game, "--external", "--json"],
    );
    let external: serde_json::Value =
        serde_json::from_slice(&external.stdout).expect("parse external assets");
    let inventory = external.get("targets").and_then(Value::as_array).expect("inventory");
    assert_eq!(inventory.len(), 2);
    let delta_only = inventory
        .iter()
        .find(|entry| entry.pointer("/providers/0").and_then(Value::as_str) == Some("delta"))
        .expect("delta-only target is listed");
    assert!(
        delta_only
            .get("target")
            .and_then(Value::as_str)
            .expect("target text")
            .ends_with("pedmaterials.meta")
    );
    let from_alpha = run(
        &root,
        &[
            "assets", "targets", "--game", &game, "--external", "--from", "alpha", "--json",
        ],
    );
    let from_alpha: serde_json::Value =
        serde_json::from_slice(&from_alpha.stdout).expect("parse filtered assets");
    assert_eq!(
        from_alpha.get("targets").and_then(Value::as_array).expect("targets").len(),
        1,
        "the mod filter keeps only targets that mod writes"
    );
    let by_name = run(
        &root,
        &[
            "assets", "targets", "--game", &game, "--external", "--match", "pedmaterials.meta",
            "--json",
        ],
    );
    let by_name: serde_json::Value =
        serde_json::from_slice(&by_name.stdout).expect("parse matched assets");
    assert_eq!(
        by_name.get("targets").and_then(Value::as_array).expect("targets").len(),
        1
    );

    let preflight = run(
        &root,
        &["preflight", "targets", "--game", &game, "--json", "--force"],
    );
    let preflight: serde_json::Value =
        serde_json::from_slice(&preflight.stdout).expect("parse preflight report");
    let warnings: Vec<&str> = preflight
        .get("warnings")
        .and_then(Value::as_array)
        .expect("warnings")
        .iter()
        .filter_map(|warning| warning.as_str())
        .collect();
    assert!(
        warnings
            .iter()
            .any(|warning| warning.contains("external-tool target(s)")),
        "{warnings:?}"
    );

    // The gate's conflict item counts the undecided external-tool targets even
    // when the profile has no copied-file conflict.
    let gate = run(&root, &["report", "gate", "targets", "--game", &game, "--json"]);
    let gate: serde_json::Value =
        serde_json::from_slice(&gate.stdout).expect("parse gate report");
    let conflicts_item = gate
        .get("items")
        .and_then(Value::as_array)
        .expect("gate items")
        .iter()
        .find(|item| item.get("id").and_then(Value::as_str) == Some("conflicts"))
        .expect("conflicts gate item");
    let detail = conflicts_item.get("detail").and_then(Value::as_str).expect("detail");
    assert!(
        detail.contains("shared external-tool target(s)"),
        "{detail}"
    );
    assert!(detail.contains("undecided"), "{detail}");
    assert_eq!(
        conflicts_item.get("status").and_then(Value::as_str),
        Some("attention"),
        "{detail}"
    );

    // Recording a choice silences the undecided warning and appears in reports.
    let target = "update/update.rpf::common/data/ai/weapons.meta";
    run(
        &root,
        &["step-choice", "targets", target, "alpha", "--game", &game],
    );
    let decided = run(&root, &["conflicts", "targets", "--game", &game, "--json"]);
    let decided: serde_json::Value =
        serde_json::from_slice(&decided.stdout).expect("parse decided conflicts");
    assert_eq!(
        decided.pointer("/manual_step_targets/0/chosen").and_then(Value::as_str),
        Some("alpha")
    );
    let decided_text = run(&root, &["conflicts", "targets", "--game", &game]);
    assert!(
        String::from_utf8_lossy(&decided_text.stdout).contains("(apply: alpha)"),
        "the text report shows the decision"
    );
    let resolved = run(
        &root,
        &["preflight", "targets", "--game", &game, "--json", "--force"],
    );
    let resolved: serde_json::Value =
        serde_json::from_slice(&resolved.stdout).expect("parse resolved preflight");
    let resolved_warnings: Vec<&str> = resolved
        .get("warnings")
        .and_then(Value::as_array)
        .expect("warnings")
        .iter()
        .filter_map(|warning| warning.as_str())
        .collect();
    assert!(
        !resolved_warnings
            .iter()
            .any(|warning| warning.contains("external-tool target(s)")),
        "{resolved_warnings:?}"
    );

    // A mod that does not write the target cannot be chosen for it.
    run_expect_failure(
        &root,
        &["step-choice", "targets", target, "delta", "--game", &game],
    );
    run(
        &root,
        &["step-unchoice", "targets", target, "--game", &game],
    );
    let undecided = run(&root, &["conflicts", "targets", "--game", &game, "--json"]);
    let undecided: serde_json::Value =
        serde_json::from_slice(&undecided.stdout).expect("parse undecided conflicts");
    assert!(undecided.pointer("/manual_step_targets/0/chosen").is_none());

    // The provider a file copy would keep (latest load order) can be recorded
    // in bulk; the preview changes nothing until --apply.
    let suggested = run(
        &root,
        &["step-suggest", "targets", "--game", &game, "--json"],
    );
    let suggested: serde_json::Value =
        serde_json::from_slice(&suggested.stdout).expect("parse step suggestions");
    assert_eq!(suggested.get("shared").and_then(Value::as_u64), Some(1));
    assert_eq!(suggested.get("undecided").and_then(Value::as_u64), Some(1));
    assert_eq!(suggested.get("applied").and_then(Value::as_u64), Some(0));
    assert_eq!(
        suggested.pointer("/suggestions/0/suggested").and_then(Value::as_str),
        Some("beta")
    );
    let applied = run(
        &root,
        &["step-suggest", "targets", "--game", &game, "--apply"],
    );
    assert!(
        String::from_utf8_lossy(&applied.stdout).contains("applied 1 decision(s)"),
        "{}",
        String::from_utf8_lossy(&applied.stdout)
    );
    let decided = run(&root, &["conflicts", "targets", "--game", &game, "--json"]);
    let decided: serde_json::Value =
        serde_json::from_slice(&decided.stdout).expect("parse decided conflicts");
    assert_eq!(
        decided.pointer("/manual_step_targets/0/chosen").and_then(Value::as_str),
        Some("beta")
    );
    run(
        &root,
        &["step-unchoice", "targets", target, "--game", &game],
    );
    let profile_text = fs::read_to_string(
        root.join(".sa-mod-manager").join("profiles").join("targets.json"),
    )
    .expect("read profile");
    assert!(
        !profile_text.contains("step_choices"),
        "clearing every choice removes the field: {profile_text}"
    );

    // A decision left behind for a target that is no longer shared is stale:
    // doctor names it instead of letting the map look resolved.
    let profile_path = root
        .join(".sa-mod-manager")
        .join("profiles")
        .join("targets.json");
    let mut stale_profile: serde_json::Value =
        serde_json::from_str(&profile_text).expect("parse profile");
    stale_profile.as_object_mut().expect("a profile object").insert(
        "step_choices".to_string(),
        serde_json::json!({
            "update/update.rpf::gone.meta": "alpha",
        }),
    );
    fs::write(
        &profile_path,
        serde_json::to_string_pretty(&stale_profile).expect("serialize profile"),
    )
    .expect("write stale profile");
    // Doctor audits the active profile; make the fixture's profile active.
    run(&root, &["profile-use", "targets", "--game", &game]);
    // Doctor exits nonzero when it has findings; the JSON still prints first.
    let doctor = run_expect_failure(&root, &["doctor", "--game", &game, "--json"]);
    let doctor: serde_json::Value =
        serde_json::from_slice(&doctor.stdout).expect("parse doctor report");
    let findings: Vec<&str> = doctor
        .get("findings")
        .and_then(Value::as_array)
        .expect("findings")
        .iter()
        .filter_map(|finding| finding.get("title").and_then(Value::as_str))
        .collect();
    assert!(
        findings
            .iter()
            .any(|title| title.contains("step choice")),
        "{findings:?}"
    );
    let preflight = run(
        &root,
        &["preflight", "targets", "--game", &game, "--json", "--force"],
    );
    let preflight: serde_json::Value =
        serde_json::from_slice(&preflight.stdout).expect("parse preflight");
    let warnings: Vec<&str> = preflight
        .get("warnings")
        .and_then(Value::as_array)
        .expect("warnings")
        .iter()
        .filter_map(|warning| warning.as_str())
        .collect();
    assert!(
        warnings
            .iter()
            .any(|warning| warning.contains("no longer match profile content")),
        "{warnings:?}"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// Cases for `conflicts_json_reports_shared_external_tool_targets`, declared apart from the logic that reads them.
pub(super) fn conflicts_json_reports_shared_external_tool_targets_cases() -> Vec<(&'static str, &'static str, &'static str)>
{
    return vec![ ("alpha", "alpha.oiv", "weapons"), ("beta", "beta.oiv", "weapons"), ("gamma", "Uninstaller.oiv", "weapons"), ("delta", "delta.oiv", "pedmaterials"),];
}
