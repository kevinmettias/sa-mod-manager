//! Tests for the doctor of a game no shipped package knows: its package's own
//! `diagnose` plugin, what the package declares as data, and the collectors
//! every game shares.

use super::*;
use crate::test_support::{AddedPackages, StubGame, remove_fixture_tree, test_fixture_root};

/// A runtime of a kind the host has never heard of.
const RUNTIME: &str = r#"
[[runtime]]
name = "Script Hook"
asi = "ScriptHook.dll"
folder = "hooks"
kind = "script-hook"
missing_severity = "error"
"#;

const CHECKS: &str = r#"
[[check]]
id = "patch"
label = "Community patch"
path = "patch.dll"
required = true

[[provider_file]]
names = ["patch.dll", "patch-lite.dll"]
"#;

const ANSWER: &str = r#"{"activated_profile":null,"findings":[
    {"id":"hook.outdated","severity":"warning","category":"hook","title":"The hook is outdated",
     "detail":"Version 1 is installed.","evidence":["ScriptHook.log"],"suggested_fix":"Update it."}]}"#;

/// The plugin answers only a request that says a `script-hook` runtime is
/// declared, so its finding proves the facts reached it.
fn hook_game() -> StubGame<'static>
{
    return StubGame {
        id: "hook-game",
        operations: &["diagnose"],
        needle: r#""kind":"script-hook""#,
        accepted: ANSWER,
        refused: r#"{"error":"the request names no script-hook runtime"}"#,
        capabilities: &[("infrastructure", RUNTIME), ("diagnostics", CHECKS)],
    };
}

/// An install of `game` with a failed run and an aborted import: findings of
/// the collectors every game shares.
struct Installed
{
    folder: PathBuf,
    root: PathBuf,
    _packages: AddedPackages,
}

fn install(name: &str, game: &StubGame<'_>) -> Installed
{
    let folder = test_fixture_root(name);
    let packages = folder.join("packages");
    game.write(&packages);
    let root = folder.join("game");
    game.install(&root);
    let state = state_directory(&root);
    fs::create_dir_all(state.join("library").join("aborted")).fixture("create an aborted import");
    let journals = state.join("journals");
    fs::create_dir_all(&journals).fixture("create the journals");
    let run = journals.join("run-1.journal");
    fs::write(&run, "version=1\ntxid=run-1\nprofile=p\nmode=ephemeral-run\ncreated_unix=1\n")
        .fixture("write the run journal");
    crate::planning::write_run_outcome(
        &state,
        &crate::planning::RunOutcome {
            version: 1,
            txid: crate::planning::txid_from_journal(&run),
            profile: "p".to_string(),
            result: crate::planning::RUN_RESULT_GAME_ERROR.to_string(),
            exit_code: Some(1),
            duration_ms: None,
            launch_args: Vec::new(),
            started_unix: 1,
            finished_unix: super::last_run::FINISHED_UNIX,
        },
    )
    .fixture("record the failed run");
    return Installed { folder: folder.clone(), root, _packages: AddedPackages::load(&packages) };
}

fn finding<'a>(report: &'a DoctorReport, id: &str) -> Option<&'a Finding>
{
    return report.findings.iter().find(|finding| return finding.id == id);
}

#[test]
fn an_external_package_gets_its_own_findings_and_the_shared_ones()
{
    let installed = install("doctor_external_package", &hook_game());

    let report = collect_doctor_report(&installed.root).fixture("doctor report");

    let ids: Vec<&str> = report.findings.iter().map(|finding| return finding.id.as_str()).collect();
    let own = finding(&report, "hook.outdated").fixture("the package's own finding");
    assert_eq!(own.severity, Severity::Warning, "{ids:?}");
    assert_eq!(own.evidence, vec!["ScriptHook.log".to_string()]);
    assert_eq!(own.suggested_fix.as_deref(), Some("Update it."));
    let declared = finding(&report, "package.patch").fixture("the declared check");
    assert_eq!(declared.severity, Severity::Error, "{ids:?}");
    assert!(ids.contains(&"library.unreferenced"), "the library is checked: {ids:?}");
    assert!(ids.contains(&"run.last_failed"), "the last run is checked: {ids:?}");
    assert!(report.last_run.is_some(), "and shown");
    remove_fixture_tree(&installed.folder);
}

#[test]
fn a_missing_runtime_of_any_declared_kind_is_reported()
{
    let installed = install("doctor_declared_runtime", &hook_game());

    let report = collect_doctor_report(&installed.root).fixture("doctor report");
    let missing = finding(&report, "runtime.script-hook.missing").fixture("the missing runtime");
    assert_eq!(missing.severity, Severity::Error, "the package sets the severity");
    assert_eq!(missing.title, "Script Hook is not installed");

    fs::write(installed.root.join("ScriptHook.dll"), b"hook").fixture("install the runtime");
    let report = collect_doctor_report(&installed.root).fixture("doctor report");
    assert!(finding(&report, "runtime.script-hook.missing").is_none(), "an installed one is not");
    remove_fixture_tree(&installed.folder);
}

#[test]
fn the_plugin_is_told_which_imported_mod_has_a_file_the_package_asks_about()
{
    let game = StubGame { needle: r#""patch.dll|patch-lite.dll":""#, ..hook_game() };
    let installed = install("doctor_provider_hint", &game);
    let without = collect_doctor_report(&installed.root).fixture("doctor report");
    assert!(finding(&without, "hook.outdated").is_none(), "no imported mod has either file yet");

    let config = state_directory(&installed.root).join("mods").join("patch");
    let source = state_directory(&installed.root).join("library").join("patch").join("source");
    fs::create_dir_all(&config).fixture("create the config folder");
    fs::create_dir_all(&source).fixture("create the imported mod");
    fs::write(source.join("patch-lite.dll"), b"patch").fixture("write the imported file");
    let mod_json = serde_json::json!({
        "version": 1, "id": "patch", "package": "x", "source_root": source.display().to_string(),
        "enabled": true, "install_roots": []
    });
    fs::write(config.join("mod.json"), mod_json.to_string()).fixture("write the config");

    let report = collect_doctor_report(&installed.root).fixture("doctor report");
    assert!(finding(&report, "hook.outdated").is_some(), "the hint reached the plugin");
    remove_fixture_tree(&installed.folder);
}

#[test]
fn a_package_without_the_plugin_still_gets_the_shared_findings()
{
    let game = StubGame { operations: &["propose_operations"], ..hook_game() };
    let installed = install("doctor_no_diagnose", &game);

    let report = collect_doctor_report(&installed.root).fixture("doctor report");

    assert!(finding(&report, "doctor.diagnose_failed").is_none(), "nothing failed");
    assert!(finding(&report, "hook.outdated").is_none());
    assert!(finding(&report, "package.patch").is_some());
    assert!(finding(&report, "run.last_failed").is_some());
    remove_fixture_tree(&installed.folder);
}

#[test]
fn an_answer_the_host_cannot_use_is_reported_and_adds_no_findings()
{
    for (name, answer, reason) in [
        ("error", r#"{"error":"the log is locked"}"#, "the log is locked"),
        ("shape", r#"{"findings":"none"}"#, "no `findings` list"),
        (
            "severity",
            r#"{"findings":[{"id":"hook.outdated","severity":"fatal","category":"hook","title":"t","detail":""}]}"#,
            "severity `fatal`",
        ),
    ]
    {
        let game = StubGame { accepted: answer, refused: answer, ..hook_game() };
        let installed = install(&format!("doctor_refused_{name}"), &game);

        let report = collect_doctor_report(&installed.root).fixture("doctor report");

        let failed = finding(&report, "doctor.diagnose_failed").fixture("the refusal is reported");
        assert_eq!(failed.severity, Severity::Warning);
        assert!(failed.detail.contains(reason), "{name}: {}", failed.detail);
        assert!(finding(&report, "hook.outdated").is_none(), "{name}: nothing of the answer is kept");
        assert!(finding(&report, "run.last_failed").is_some(), "{name}: the shared findings remain");
        remove_fixture_tree(&installed.folder);
    }
}
