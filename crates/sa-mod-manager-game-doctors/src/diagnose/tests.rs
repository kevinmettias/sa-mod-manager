//! Tests that drive each package's doctor through the `diagnose` request the
//! host sends.

use crate::games;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// A game folder removed again when the test ends.
struct Install
{
    root: PathBuf,
}

impl Install
{
    fn new(files: &[(&str, &[u8])]) -> Self
    {
        // scope: allow: one counter keeps the folders of parallel tests apart
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-diagnose-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&root).expect("create install");
        for (relative, bytes) in files
        {
            let path = root.join(relative);
            fs::create_dir_all(path.parent().expect("a file has a folder")).expect("create folder");
            fs::write(path, bytes).expect("write file");
        }
        return Self { root };
    }

    /// The facts every request carries, with `extra` fields over them.
    fn diagnose(&self, doctor: fn(&Value) -> Value, extra: Value) -> Value
    {
        let root = slash(&self.root);
        let mut request = json!({
            "root": root,
            "game_root": root,
            "inspected_root": root,
            "install_root": root,
            "limits": { "log_tail_bytes": 1024 * 1024, "control_file_bytes": 1024 * 1024 },
        });
        let fields = request.as_object_mut().expect("a request is an object");
        for (key, value) in extra.as_object().expect("extra facts are an object")
        {
            fields.insert(key.clone(), value.clone());
        }
        return doctor(&request);
    }
}

impl Drop for Install
{
    fn drop(&mut self)
    {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn slash(path: &Path) -> String
{
    return path.to_string_lossy().replace('\\', "/");
}

fn finding<'a>(answer: &'a Value, id: &str) -> Option<&'a Value>
{
    return answer["findings"].as_array()?.iter().find(|finding| return finding["id"] == id);
}

#[test]
fn the_gta_iv_doctor_reads_the_logs_and_hints_the_host_names()
{
    let install = Install::new(&[
        ("GTAIV.exe", b"exe"),
        ("scripts/MyScript.net.dll", b"dll"),
        ("ScriptHookDotNet.log", b"Loaded\nException: NullReferenceException in MyScript\n"),
    ]);
    let answer = install.diagnose(
        games::grand_theft_auto_iv,
        json!({
            "runtime_logs": ["ScriptHookDotNet.log"],
            "hints": { "ScriptHookDotNet.asi": "Imported mod `hooks` provides it." },
        }),
    );
    assert!(finding(&answer, "gta-iv.exe").is_some(), "{answer}");
    assert!(finding(&answer, "gta-iv.log.errors").is_some(), "{answer}");
    let loader = finding(&answer, "gta-iv.scripts.missing_dotnet_loader").expect("the loader is missing");
    assert!(
        loader["detail"].as_str().is_some_and(|detail| return detail.contains("Imported mod `hooks`")),
        "{loader}"
    );
}

#[test]
fn the_gta_v_doctor_reports_its_own_install()
{
    let install = Install::new(&[("GTA5.exe", b"exe"), ("BattlEye/BEService.exe", b"exe")]);
    let answer = install.diagnose(games::grand_theft_auto_v, json!({}));
    assert!(finding(&answer, "gta-v.exe").is_some(), "{answer}");
    assert!(finding(&answer, "gta-v.battleye").is_some(), "{answer}");
}

#[test]
fn a_juiced_settings_file_alone_shows_the_patch()
{
    let install = Install::new(&[("SR2_pc.exe", b"exe"), ("juiced.ini", b"[settings]")]);
    let variants = json!({ "variants": [{ "executables": ["SR2_pc.exe"], "episodes": [] }] });
    let answer = install.diagnose(games::saints_row_2, variants);
    assert!(finding(&answer, "saints-row.juiced").is_some(), "{answer}");
}

#[test]
fn each_saints_row_package_runs_its_own_edition()
{
    let install = Install::new(&[
        ("SR2_pc.exe", b"exe"),
        ("Juiced/readme.txt", b"juiced"),
        ("changelist.txt", b"12345\r\n"),
    ]);
    let variants = json!({ "variants": [{ "executables": ["SR2_pc.exe"], "episodes": [] }] });

    let second = install.diagnose(games::saints_row_2, variants.clone());
    assert!(finding(&second, "saints-row.SR2_pc.exe").is_some(), "{second}");
    assert!(finding(&second, "saints-row.juiced").is_some(), "{second}");
    assert!(finding(&second, "saints-row.changelist").is_none(), "{second}");

    let third = install.diagnose(games::saints_row_3, variants.clone());
    assert!(finding(&third, "saints-row.juiced").is_none(), "{third}");
    assert!(finding(&third, "saints-row.changelist").is_some(), "{third}");

    let remastered = install.diagnose(games::saints_row_3_remastered, variants);
    assert!(finding(&remastered, "saints-row.SR2_pc.exe").is_some(), "{remastered}");
    assert!(finding(&remastered, "saints-row.juiced").is_none(), "{remastered}");
    assert!(finding(&remastered, "saints-row.changelist").is_none(), "{remastered}");
}

#[test]
fn the_san_andreas_doctor_joins_install_and_loader_findings()
{
    let install = Install::new(&[
        ("modloader/Mystery Mod/a.dff", b"dff"),
        ("modloader/Managed Mod/b.dff", b"dff"),
    ]);
    let folder = format!("{}/modloader", slash(&install.root));
    let answer = install.diagnose(
        games::grand_theft_auto_san_andreas,
        json!({
            "active_profile": "stress",
            "bootstrap_executables": ["gta_sa.exe"],
            "infrastructure": [{
                "label": "Mod Loader ASI",
                "relative": "modloader.asi",
                "present": false,
                "missing_severity": "error",
            }],
            "hints": { "modloader.asi": "Imported mod `loader` provides it." },
            "mods": [{ "id": "managed", "targets": ["modloader/Managed Mod"] }],
            "runtimes": [{
                "kind": "modloader",
                "capabilities": ["folder-priorities"],
                "folder": folder,
                "config_file": format!("{folder}/modloader.ini"),
                "library_names": ["modloader.asi"],
                "folder_priorities": {
                    "loader": {
                        "default_priority": 50, "priority_limit": 100, "default_profile": "Default", "managed_prefix": "SAMM_",
                    },
                    "config_text": "[Folder.Config]\nProfile = SAMM_other\n",
                    "log": { "version": "0.3.9", "errors": [], "warnings": [], "truncated": false },
                    "managed_profile": "SAMM_stress",
                    "stale_profiles": ["SAMM_gone"],
                    "reset_active_profile": false,
                    "installed_folders": [],
                },
            }],
        }),
    );
    assert_eq!(answer.get("activated_profile"), Some(&json!("SAMM_other")), "{answer}");
    for id in [
        "bootstrap.exe_missing",
        "cleo.runtime_missing",
        "modloader.version",
        "activation.managed_profile_inactive",
        "modloader.stale_managed_profiles",
    ]
    {
        assert!(finding(&answer, id).is_some(), "{id} is missing from {answer}");
    }
    let missing = finding(&answer, "bootstrap.modloader.asi.missing").expect("the loader is missing");
    assert_eq!(missing["severity"], "error");
    assert!(
        missing["detail"].as_str().is_some_and(|detail| return detail.contains("Imported mod `loader`")),
        "{missing}"
    );
    let unmanaged = finding(&answer, "modloader.unmanaged_folders").expect("one folder is unmanaged");
    assert_eq!(unmanaged["evidence"], json!(["Mystery Mod"]));
}

#[test]
fn a_profile_that_the_manager_names_at_the_start_is_the_active_one()
{
    // Such a start leaves the choice in modloader.ini alone. The first page
    // said during every session that the profile was not active.
    let install = Install::new(&[("gta_sa.exe", b"exe")]);
    let folder = format!("{}/modloader", slash(&install.root));
    let diagnose = |is_started_by_manager: bool| {
        return install.diagnose(
            games::grand_theft_auto_san_andreas,
            json!({
                "active_profile": "stress",
                "runtimes": [{
                    "kind": "modloader",
                    "name": "ModLoader",
                    "capabilities": ["folder-priorities"],
                    "folder": folder,
                    "config_file": format!("{folder}/modloader.ini"),
                    "library_names": ["modloader.asi"],
                    "folder_priorities": {
                        "loader": {
                            "default_priority": 50, "priority_limit": 100, "default_profile": "Default", "managed_prefix": "SAMM_",
                        },
                        "config_text": "[Profiles.SAMM_stress.Priority]\nFixes = 60\n",
                        "managed_profile": "SAMM_stress",
                        "started_by_manager": is_started_by_manager,
                        "stale_profiles": [],
                        "reset_active_profile": false,
                        "installed_folders": [],
                    },
                }],
            }),
        );
    };

    let playing = diagnose(true);
    assert_eq!(playing.get("activated_profile"), Some(&json!("SAMM_stress")), "{playing}");
    assert!(finding(&playing, "activation.managed_profile_inactive").is_none(), "{playing}");

    let left_behind = diagnose(false);
    assert_eq!(left_behind.get("activated_profile"), Some(&json!("Default")), "{left_behind}");
    assert!(finding(&left_behind, "activation.managed_profile_inactive").is_some(), "{left_behind}");
}

#[test]
fn settings_of_the_loader_that_a_run_took_out_again_are_no_warning()
{
    let install = Install::new(&[("modloader.asi", b"asi")]);
    let folder = format!("{}/modloader", slash(&install.root));
    let answer = install.diagnose(
        games::grand_theft_auto_san_andreas,
        json!({
            "active_profile": "stress",
            "runtimes": [{
                "kind": "modloader",
                "name": "ModLoader",
                "capabilities": ["folder-priorities"],
                "folder": folder,
                "config_file": format!("{folder}/modloader.ini"),
                "library_names": ["modloader.asi"],
                "folder_priorities": {
                    "loader": {
                        "default_priority": 50, "priority_limit": 100, "default_profile": "Default", "managed_prefix": "SAMM_",
                    },
                    "managed_profile": "SAMM_stress",
                    "started_by_manager": false,
                    "stale_profiles": [],
                    "reset_active_profile": false,
                    "installed_folders": [],
                },
            }],
        }),
    );
    let missing = finding(&answer, "modloader.ini_missing").expect("the file is not there");
    assert_eq!(missing.get("severity"), Some(&json!("info")), "{missing}");
}

#[test]
fn a_quoted_log_line_is_cut_to_what_the_host_accepts()
{
    let log = format!("ERROR: failed {}", "x".repeat(200_000));
    let install = Install::new(&[("SR2_pc.exe", b"exe"), ("Juiced/logs/game.log", log.as_bytes())]);
    let answer = install.diagnose(games::saints_row_2, json!({}));
    let errors = finding(&answer, "saints-row.juiced_log_errors").expect("the log has an error");
    let line = errors.pointer("/evidence/0").and_then(Value::as_str).expect("an evidence line");
    assert!(line.starts_with("game.log: ERROR: failed"), "{}", line.len());
    assert!(line.len() < 10_000, "{}", line.len());
}

#[test]
fn a_title_that_quotes_a_file_stays_one_line()
{
    let install = Install::new(&[]);
    let answer = install.diagnose(
        games::grand_theft_auto_san_andreas,
        json!({
            "runtimes": [{
                "kind": "cleo",
                "capabilities": ["script-inventory"],
                "folder": format!("{}/CLEO", slash(&install.root)),
                "script_inventory": {
                    "runtime": "cleo5",
                    "diagnostics": {
                        "blacklisted_plugins": [],
                        "fxt_conflicts": [{ "key": "AB\tC\u{1}D", "files": ["a.fxt", "b.fxt"] }],
                        "script_issues": [],
                    },
                },
            }],
        }),
    );
    let conflict = finding(&answer, "cleo.fxt_conflict").expect("the text key is in conflict");
    let title = conflict["title"].as_str().expect("a title is text");
    assert!(title.ends_with("AB C D"), "{title}");
}

#[test]
fn a_quoted_command_file_is_cut_to_what_the_host_accepts()
{
    let command = "-norestrictions ".repeat(20_000);
    let install = Install::new(&[("GTAIV.exe", b"exe"), ("commandline.txt", command.as_bytes())]);
    let answer = install.diagnose(games::grand_theft_auto_iv, json!({}));
    let findings = answer
        .get("findings")
        .and_then(Value::as_array)
        .expect("the doctor answers with findings");
    let quoted = findings
        .iter()
        .filter_map(|finding| return finding["detail"].as_str())
        .find(|detail| return detail.contains("-norestrictions"))
        .expect("the command file is quoted");
    assert!(quoted.len() < 10_000, "{}", quoted.len());
}

#[test]
fn a_built_environment_does_not_move_the_checks_of_a_game_without_one()
{
    // The host names both the game folder and the tree the profile runs from.
    // These doctors describe the game folder itself.
    let install = Install::new(&[("GTAIV.exe", b"exe")]);
    let environment = install.root.join("state/deployments/stress/root");
    fs::create_dir_all(&environment).expect("create environment");
    let answer =
        install.diagnose(games::grand_theft_auto_iv, json!({ "inspected_root": slash(&environment) }));
    let executable = finding(&answer, "gta-iv.exe").expect("the executable is checked");
    assert_ne!(executable["severity"], "error", "{executable}");
}
