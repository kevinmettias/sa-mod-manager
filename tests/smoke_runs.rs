//! End-to-end smoke tests for the mutating run path. They use the real binary
//! against temporary game folders, so activation/journal/cleanup regressions are
//! caught without touching a real install.

mod harness;

use std::fs;
use std::path::PathBuf;

use harness::*;

#[test]
fn sa_activation_incremental_and_cleanup_are_reversible()
{
    let root = temp_root("sa");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let modloader = root.join("modloader");
    fs::create_dir_all(&modloader).expect("create modloader");
    let ini = modloader.join("modloader.ini");
    let original_ini = b"[Folder.Config]\nProfile = Default\n".to_vec();
    fs::write(&ini, &original_ini).expect("write ini");

    run(&root, &["init", "--game", &root.display().to_string()]);
    let source = root.join("sources").join("smoke");
    make_payload(&source, "smoke.txt");
    write_mod_config(&root, "smoke", &source, "modloader/SmokeMod", "modloader");
    let config = root
        .join(".sa-mod-manager")
        .join("mods")
        .join("smoke")
        .join("mod.json");
    write_profile(&root, "smoke", "smoke", &config);

    run(
        &root,
        &[
            "prepare-run",
            "smoke",
            "--activate",
            "--game",
            &root.display().to_string(),
        ],
    );
    let activated = fs::read_to_string(&ini).expect("read activated ini");
    assert!(activated.contains("Profile = SAMM_smoke"));
    assert!(root.join("modloader").join("SmokeMod").join("smoke.txt").is_file());

    // Journal txids are second-granular; separate the two runs.
    std::thread::sleep(std::time::Duration::from_millis(1100)); // flakiness: allow: journals are named by whole seconds; the sleep starts the second run in a later second
    // A second materialization must not copy anything again.
    run(
        &root,
        &["prepare-run", "smoke", "--game", &root.display().to_string()],
    );
    let second = fs::read_to_string(latest_journal(&root)).expect("read second journal");
    assert!(
        !second.lines().any(|line| line.starts_with("copy=") || line.starts_with("new=")),
        "incremental run copied files: {second}"
    );

    // A machine-readable deploy report names the journal a tool can hand back
    // to cleanup-run and the arguments a launched run would use.
    let report = run(
        &root,
        &[
            "prepare-run",
            "smoke",
            "--json",
            "--game",
            &root.display().to_string(),
        ],
    );
    let report: serde_json::Value =
        serde_json::from_slice(&report.stdout).expect("parse prepare-run report");
    assert_eq!(report["profile"], "smoke");
    assert_eq!(report["launched"], false);
    assert_eq!(report["launch_args"].as_array().map(Vec::len), Some(0));
    let journal = report["journal"].as_str().expect("report names a journal");
    assert!(PathBuf::from(journal).is_file(), "{journal}");

    // Clean newest first, then the activation run.
    let mut journals: Vec<PathBuf> = fs::read_dir(root.join(".sa-mod-manager").join("journals"))
        .expect("journals")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .collect();
    // By creation time, as the window orders them: two runs in one second
    // share a stem, and the later one's `-1` sorts before `.journal` by name.
    journals.sort_by_key(|journal| journal_created(journal));
    for journal in journals.iter().rev()
    {
        run(
            &root,
            &[
                "cleanup-run",
                &journal.display().to_string(),
                "--game",
                &root.display().to_string(),
            ],
        );
    }
    assert_eq!(
        fs::read(&ini).expect("read restored ini"),
        original_ini,
        "cleanup must restore modloader.ini byte-for-byte"
    );
    assert!(!root.join("modloader").join("SmokeMod").join("smoke.txt").exists());
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn profile_line_patches_apply_after_copy_and_cleanup_restores()
{
    let root = temp_root("line-patch");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let modloader = root.join("modloader");
    fs::create_dir_all(&modloader).expect("create modloader");
    fs::write(
        modloader.join("modloader.ini"),
        b"[Folder.Config]\nProfile = Default\n",
    )
    .expect("write ini");
    fs::create_dir_all(root.join("data")).expect("create data");
    let target = root.join("data").join("settings.ini");
    let original = b"[health]\nmax=100\narmor=100\n";
    fs::write(&target, original).expect("write target");

    run(&root, &["init", "--game", &root.display().to_string()]);
    run(
        &root,
        &["profile-new", "patched", "--game", &root.display().to_string()],
    );
    run(
        &root,
        &[
            "profile-patch",
            "patched",
            "data/settings.ini",
            "--op",
            "replace-line",
            "--match",
            "max=",
            "--line",
            "max=999",
            "--game",
            &root.display().to_string(),
        ],
    );
    // A hand-written key patch may spell the key/section in another case; the
    // file's own spelling is replaced, not duplicated.
    run(
        &root,
        &[
            "profile-patch",
            "patched",
            "data/settings.ini",
            "--op",
            "set-key",
            "--key",
            "ARMOR",
            "--value",
            "50",
            "--section",
            "HEALTH",
            "--game",
            &root.display().to_string(),
        ],
    );
    let listed = run(
        &root,
        &[
            "profile-patches",
            "patched",
            "--game",
            &root.display().to_string(),
        ],
    );
    assert!(String::from_utf8_lossy(&listed.stdout).contains("max=999"));

    run(
        &root,
        &[
            "prepare-run",
            "patched",
            "--game",
            &root.display().to_string(),
        ],
    );
    let patched = fs::read_to_string(&target).expect("read patched file");
    assert_eq!(
        patched,
        "[health]\nmax=999\narmor=50\n",
        "the case-insensitive key patch edits the existing line"
    );

    let journal = latest_journal(&root);
    run(
        &root,
        &[
            "cleanup-run",
            &journal.display().to_string(),
            "--game",
            &root.display().to_string(),
        ],
    );
    let restored = fs::read(&target).expect("read restored file");
    assert_eq!(restored, original, "cleanup restores the pre-run bytes");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn skipped_files_are_not_materialized()
{
    let root = temp_root("skip");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &root.display().to_string()]);
    let source = root.join("sources").join("skip");
    make_payload(&source, "keep.txt");
    fs::write(source.join("payload").join("skip.txt"), b"skip").expect("write payload");
    write_mod_config(&root, "skip", &source, "modloader/SkipMod", "modloader");
    let config = root
        .join(".sa-mod-manager")
        .join("mods")
        .join("skip")
        .join("mod.json");
    write_profile_with_skip(&root, "skip", "skip", &config, &["skip.txt"]);

    run(
        &root,
        &["prepare-run", "skip", "--game", &root.display().to_string()],
    );
    let target = root.join("modloader").join("SkipMod");
    assert!(target.join("keep.txt").is_file());
    assert!(!target.join("skip.txt").exists(), "skipped file was copied");
    let journal_path = latest_journal(&root);
    let journal = fs::read_to_string(&journal_path).expect("read journal");
    assert!(journal.contains("skip_file=skip.txt"));
    run(
        &root,
        &[
            "cleanup-run",
            &journal_path.display().to_string(),
            "--game",
            &root.display().to_string(),
        ],
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// The two mods' payload texts, by source folder name.
const SAMPLE_CONFLICT_CONTENTS: [(&str, &str); 2] = [("a", "from-a"), ("b", "from-b")];

#[test]
fn file_winner_override_beats_later_load_order()
{
    let root = temp_root("winner");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &root.display().to_string()]);
    let source_a = root.join("sources").join("a");
    let source_b = root.join("sources").join("b");
    for (name, content) in SAMPLE_CONFLICT_CONTENTS
    {
        let source = root.join("sources").join(name);
        fs::create_dir_all(source.join("payload")).expect("create source");
        fs::write(source.join("payload").join("same.txt"), content).expect("write payload");
    }
    write_mod_config(&root, "a", &source_a, "modloader/WinMod", "modloader");
    write_mod_config(&root, "b", &source_b, "modloader/WinMod", "modloader");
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
        "name": "winner",
        "game_root": root.display().to_string(),
        "winners": {"modloader/WinMod/same.txt": "a"},
        "mods": [
            {"id": "a", "enabled": true, "load_order": 100, "config": config_a.display().to_string()},
            {"id": "b", "enabled": true, "load_order": 200, "config": config_b.display().to_string()},
        ]
    });
    fs::write(
        root.join(".sa-mod-manager").join("profiles").join("winner.json"),
        serde_json::to_string_pretty(&profile).expect("serialize profile"),
    )
    .expect("write profile");

    run(
        &root,
        &["prepare-run", "winner", "--game", &root.display().to_string()],
    );
    let copied = fs::read_to_string(root.join("modloader").join("WinMod").join("same.txt"))
        .expect("read copied file");
    assert_eq!(copied, "from-a", "winner override must beat load order");
    let journal = fs::read_to_string(latest_journal(&root)).expect("read journal");
    assert!(journal.contains("skip_winner="));
    let journal_path = latest_journal(&root);
    run(
        &root,
        &[
            "cleanup-run",
            &journal_path.display().to_string(),
            "--game",
            &root.display().to_string(),
        ],
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn gta_iv_plugin_deploy_and_cleanup()
{
    let root = temp_root("gtaiv");
    fs::write(root.join("GTAIV.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &root.display().to_string()]);
    let source = root.join("sources").join("probe");
    make_payload(&source, "Probe.asi");
    write_mod_config(&root, "probe", &source, "plugins", "asi");
    let config = root
        .join(".sa-mod-manager")
        .join("mods")
        .join("probe")
        .join("mod.json");
    write_profile(&root, "smoke", "probe", &config);

    run(
        &root,
        &["prepare-run", "smoke", "--game", &root.display().to_string()],
    );
    assert!(root.join("plugins").join("Probe.asi").is_file());
    let journal = latest_journal(&root);
    run(
        &root,
        &[
            "cleanup-run",
            &journal.display().to_string(),
            "--game",
            &root.display().to_string(),
        ],
    );
    assert!(!root.join("plugins").join("Probe.asi").exists());
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// A package carrying `scripts/` content must land in `scripts/` on GTA IV
#[test]
fn declared_metadata_round_trips_through_import()
{
    let root = temp_root("metadata-import");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let mut plugin_data = Vec::new();
    {
        let master = "Skyrim.esm";
        plugin_data.extend_from_slice(b"MAST");
        let mut name = master.as_bytes().to_vec();
        name.push(0);
        plugin_data.extend_from_slice(&(name.len() as u16).to_le_bytes());
        plugin_data.extend_from_slice(&name);
    }
    let mut plugin = b"TES4".to_vec();
    plugin.extend_from_slice(&(plugin_data.len() as u32).to_le_bytes());
    plugin.extend_from_slice(&0u32.to_le_bytes());
    plugin.extend_from_slice(&[0u8; 12]);
    plugin.extend_from_slice(&plugin_data);

    let package = root.join("fabric-mod.zip");
    write_zip(
        &package,
        &[
            (
                "fabric.mod.json",
                br#"{"id":"examplemod","name":"Example","version":"1.2.3","depends":{"fabric-api":"*"}}"#,
            ),
            ("example/data.txt", b"payload"),
            ("Mods/Example.esp", &plugin),
        ],
    );

    run(&root, &["import", &package.display().to_string(), "--game", &game]);

    let mods_root = root.join(".sa-mod-manager").join("mods");
    let config = fs::read_dir(&mods_root)
        .expect("read mods")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path().join("mod.json"))
        .find(|path| path.is_file())
        .expect("imported mod config");
    let text = fs::read_to_string(&config).expect("read mod config");
    assert!(text.contains("\"package_metadata\""));
    assert!(text.contains("examplemod"));
    assert!(text.contains("fabric-api"));
    assert!(text.contains("bethesda"));
    assert!(text.contains("Skyrim.esm"));
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// (ScriptHookDotNet), not get classified as ModLoader content.
#[test]
fn gta_iv_scripts_archive_installs_into_scripts_folder()
{
    let root = temp_root("gtaiv-scripts");
    fs::write(root.join("GTAIV.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("script-mod.zip");
    write_zip(
        &package,
        &[
            ("scripts/MyScript.net.dll", b"dll"),
            ("scripts/MyScript.ini", b"cfg"),
        ],
    );

    run(&root, &["import", &package.display().to_string(), "--game", &game]);

    let mods_root = root.join(".sa-mod-manager").join("mods");
    let config = fs::read_dir(&mods_root)
        .expect("read mods")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path().join("mod.json"))
        .find(|path| path.is_file())
        .expect("imported mod config");
    run(
        &root,
        &[
            "profile-add",
            "default",
            &config.display().to_string(),
            "--game",
            &game,
        ],
    );

    run(&root, &["prepare-run", "default", "--game", &game]);
    let scripts = root.join("scripts");
    assert!(
        scripts.join("MyScript.net.dll").is_file(),
        "the .net.dll script was not routed to scripts/"
    );
    assert!(scripts.join("MyScript.ini").is_file());
    // It must not appear where ModLoader content used to be routed.
    assert!(!root.join("plugins").join("MyScript.net.dll").exists());

    let journal = latest_journal(&root);
    run(
        &root,
        &[
            "cleanup-run",
            &journal.display().to_string(),
            "--game",
            &game,
        ],
    );
    assert!(!scripts.join("MyScript.net.dll").exists());
    assert!(!scripts.join("MyScript.ini").exists());
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// A package carrying `update/common/...` must keep the whole overlay prefix;
/// flattening it into `update/` would break the CE overlay layout.
#[test]
fn gta_iv_update_overlay_keeps_its_subtree()
{
    let root = temp_root("gtaiv-overlay");
    fs::write(root.join("GTAIV.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("overlay.zip");
    write_zip(&package, &[("update/common/data/handling.dat", b"data")]);

    run(&root, &["import", &package.display().to_string(), "--game", &game]);

    let mods_root = root.join(".sa-mod-manager").join("mods");
    let config = fs::read_dir(&mods_root)
        .expect("read mods")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path().join("mod.json"))
        .find(|path| path.is_file())
        .expect("imported mod config");
    let document: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&config).expect("read config"))
            .expect("parse config");
    let mod_id = document["id"].as_str().expect("mod id").to_string();
    // Overlay packages can classify as a reviewed shape; approve for the run.
    run(&root, &["review", &mod_id, "approved", "--game", &game]);
    run(
        &root,
        &[
            "profile-add",
            "default",
            &config.display().to_string(),
            "--game",
            &game,
        ],
    );

    run(&root, &["prepare-run", "default", "--game", &game]);
    assert!(
        root.join("update")
            .join("common")
            .join("data")
            .join("handling.dat")
            .is_file(),
        "overlay subtree was flattened"
    );
    assert!(!root.join("update").join("data").join("handling.dat").exists());

    let journal = latest_journal(&root);
    run(
        &root,
        &[
            "cleanup-run",
            &journal.display().to_string(),
            "--game",
            &game,
        ],
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// Adopting a GTA IV install must reference the live folders, never invent a
/// modloader/ path.
#[test]
fn gta_iv_adopt_cli_creates_identity_roots()
{
    let root = temp_root("gtaiv-adopt");
    fs::write(root.join("GTAIV.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    fs::create_dir_all(root.join("plugins")).expect("create plugins");
    fs::write(root.join("plugins").join("Mod.asi"), b"asi").expect("write plugin");

    run(
        &root,
        &[
            "adopt",
            "--apply",
            "--profile",
            "adopted-iv",
            "--game",
            &game,
        ],
    );

    let profile_path = root
        .join(".sa-mod-manager")
        .join("profiles")
        .join("adopted-iv.json");
    let profile: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&profile_path).expect("read profile"))
            .expect("parse profile");
    let mut targets: Vec<String> = Vec::new();
    for entry in profile["mods"].as_array().expect("profile mods")
    {
        let config_path = entry["config"].as_str().expect("config path");
        let config: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(config_path).expect("read mod config"))
                .expect("parse mod config");
        for root in config["install_roots"].as_array().expect("install roots")
        {
            assert_ne!(root["kind"].as_str(), Some("modloader"));
            targets.push(root["target"].as_str().unwrap_or_default().to_string());
        }
    }
    assert!(targets.iter().any(|target| target == "plugins"));
    assert!(!targets.iter().any(|target| target.starts_with("modloader/")));
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// Adopting a GTA V install references the live mods/, scripts/ and lml/
/// folders as identity roots.
#[test]
fn gta_v_adopt_cli_creates_identity_roots()
{
    let root = temp_root("gta-v-adopt");
    fs::write(root.join("GTA5.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    fs::create_dir_all(root.join("mods").join("OpenIVMod")).expect("create mods");
    fs::write(root.join("mods").join("OpenIVMod").join("readme.txt"), b"x").expect("write mod");
    fs::create_dir_all(root.join("scripts")).expect("create scripts");
    fs::write(root.join("scripts").join("MyScript.net.dll"), b"dll").expect("write script");

    run(
        &root,
        &[
            "adopt",
            "--apply",
            "--profile",
            "adopted-v",
            "--game",
            &game,
        ],
    );

    let profile_path = root
        .join(".sa-mod-manager")
        .join("profiles")
        .join("adopted-v.json");
    let profile: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&profile_path).expect("read profile"))
            .expect("parse profile");
    let mut targets: Vec<String> = Vec::new();
    for entry in profile["mods"].as_array().expect("profile mods")
    {
        let config_path = entry["config"].as_str().expect("config path");
        let config: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(config_path).expect("read mod config"))
                .expect("parse mod config");
        for root in config["install_roots"].as_array().expect("install roots")
        {
            assert_ne!(root["kind"].as_str(), Some("modloader"));
            targets.push(root["target"].as_str().unwrap_or_default().to_string());
        }
    }
    assert!(targets.iter().any(|target| target == "mods"));
    assert!(targets.iter().any(|target| target == "scripts"));
    assert!(!targets.iter().any(|target| target.starts_with("modloader/")));
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// A GTA V package carrying scripts/ content must land in scripts/.
#[test]
fn gta_v_scripts_archive_installs_into_scripts_folder()
{
    let root = temp_root("gta-v-scripts");
    fs::write(root.join("GTA5.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("script-mod.zip");
    write_zip(
        &package,
        &[
            ("scripts/MyScript.net.dll", b"dll"),
            ("scripts/MyScript.ini", b"cfg"),
        ],
    );

    run(&root, &["import", &package.display().to_string(), "--game", &game]);

    let mods_root = root.join(".sa-mod-manager").join("mods");
    let config = fs::read_dir(&mods_root)
        .expect("read mods")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path().join("mod.json"))
        .find(|path| path.is_file())
        .expect("imported mod config");
    run(
        &root,
        &[
            "profile-add",
            "default",
            &config.display().to_string(),
            "--game",
            &game,
        ],
    );

    run(&root, &["prepare-run", "default", "--game", &game]);
    let scripts = root.join("scripts");
    assert!(scripts.join("MyScript.net.dll").is_file());
    assert!(scripts.join("MyScript.ini").is_file());

    let journal = latest_journal(&root);
    run(
        &root,
        &[
            "cleanup-run",
            &journal.display().to_string(),
            "--game",
            &game,
        ],
    );
    assert!(!scripts.join("MyScript.net.dll").exists());
    fs::remove_dir_all(&root).expect("remove fixture");
}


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
    let profile = serde_json::json!({
        "version": 1,
        "name": "steps",
        "game_root": root.display().to_string(),
        "mods": [
            {"id": "first", "enabled": true, "load_order": 100, "config": configs[0].display().to_string()},
            {"id": "second", "enabled": true, "load_order": 200, "config": configs[1].display().to_string()},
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
    assert_eq!(report["conflicts"].as_array().expect("conflicts").len(), 0);
    let collisions = report["manual_step_collisions"]
        .as_array()
        .expect("manual step collisions");
    assert_eq!(collisions.len(), 1);
    assert_eq!(
        collisions[0]["path"],
        "update/update.rpf/common/data/vehicles.meta"
    );
    let providers: Vec<&str> = collisions[0]["providers"]
        .as_array()
        .expect("providers")
        .iter()
        .filter_map(|provider| provider.as_str())
        .collect();
    assert_eq!(providers, vec!["first", "second"]);
    fs::remove_dir_all(&root).expect("remove fixture");
}


/// Cases for `conflicts_json_reports_shared_external_tool_steps`, declared apart from the logic that reads them.
fn conflicts_json_reports_shared_external_tool_steps_cases() -> Vec<&'static str>
{
    return vec!["first", "second"];
}
/// A real OpenIV package shape: `assembly.xml` plus `content/` files. The
/// inspector reports the archives and destinations it would write, without
/// OpenIV; a zip without the manifest is refused.
#[test]
fn oiv_inspect_lists_a_packages_install_targets()
{
    let root = temp_root("oiv-inspect");
    let package = root.join("probe.oiv");
    write_zip(
        &package,
        &[
            (
                "assembly.xml",
                br#"<?xml version="1.0" encoding="UTF-8"?>
<package version="2.0" target="Five">
<metadata>
<name>Probe Reactions</name>
<version><major>1</major><minor>2</minor></version>
<author><displayName>Someone</displayName></author>
</metadata>
<content>
<archive path="update\update.rpf" createIfNotExist="True" type="RPF7">
<add source="tune\physicstasks.ymt">\x64\data\tune\physicstasks.ymt</add>
</archive>
<archive path="common.rpf">
<add source="common\pedhealth.meta">\data\pedhealth.meta</add>
<add source="sounds\Drum &amp; Bass\hit.wav">\data\Drum &amp; Bass\hit.wav</add>
</archive>
</content>
</package>"#,
            ),
            ("content/tune/physicstasks.ymt", b"y"),
            ("content/common/pedhealth.meta", b"m"),
        ],
    );
    let output = run(
        &root,
        &[
            "oiv",
            "inspect",
            package.to_str().expect("package path"),
            "--json",
        ],
    );
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse oiv report");
    assert_eq!(report["name"], "Probe Reactions");
    assert_eq!(report["version"], "1.2"); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
    assert_eq!(report["author"], "Someone");
    let targets = report["targets"].as_array().expect("targets");
    assert_eq!(targets.len(), 3);
    assert_eq!(targets[0]["archive"], "update/update.rpf");
    assert_eq!(targets[0]["destination"], "x64/data/tune/physicstasks.ymt");
    assert_eq!(targets[1]["archive"], "common.rpf");
    assert_eq!(targets[1]["destination"], "data/pedhealth.meta");
    assert_eq!(targets[2]["source"], "sounds/Drum & Bass/hit.wav");
    assert_eq!(targets[2]["destination"], "data/Drum & Bass/hit.wav");

    let plain = run(
        &root,
        &["oiv", "inspect", package.to_str().expect("package path")],
    );
    let printed = String::from_utf8_lossy(&plain.stdout);
    assert!(printed.contains("3 install target(s)"), "{printed}");

    let plain_zip = root.join("plain.zip");
    write_zip(&plain_zip, &[("readme.txt", b"nothing")]);
    let failure = run_expect_failure(
        &root,
        &["oiv", "inspect", plain_zip.to_str().expect("plain path")],
    );
    let message = String::from_utf8_lossy(&failure.stderr);
    assert!(message.contains("assembly.xml"), "{message}");
    fs::remove_dir_all(&root).expect("remove fixture");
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
    let profile = serde_json::json!({
        "version": 1,
        "name": "targets",
        "game_root": root.display().to_string(),
        "mods": [
            {"id": "alpha", "enabled": true, "load_order": 100, "config": configs[0].display().to_string()},
            {"id": "beta", "enabled": true, "load_order": 200, "config": configs[1].display().to_string()},
            {"id": "gamma", "enabled": true, "load_order": 300, "config": configs[2].display().to_string()},
            {"id": "delta", "enabled": true, "load_order": 400, "config": configs[3].display().to_string()},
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
        report["manual_step_collisions"]
            .as_array()
            .expect("step collisions")
            .len(),
        0,
        "the package paths differ, so only the target collides"
    );
    let targets = report["manual_step_targets"]
        .as_array()
        .expect("manual step targets");
    assert_eq!(targets.len(), 1);
    assert_eq!(
        targets[0]["target"],
        "update/update.rpf::common/data/ai/weapons.meta"
    );
    let providers: Vec<&str> = targets[0]["providers"]
        .as_array()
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
    assert_eq!(summary["steps"]["shared"], 1);
    assert_eq!(summary["steps"]["decided"], 0);
    assert_eq!(summary["steps"]["undecided"], 1);
    assert_eq!(summary["steps"]["suggested_providers"][0]["mod_id"], "beta");
    assert_eq!(summary["steps"]["suggested_providers"][0]["targets"], 1);

    let text = run(&root, &["conflicts", "targets", "--game", &game]);
    let printed = String::from_utf8_lossy(&text.stdout);
    assert!(
        printed.contains("1 external-tool target(s) are written by more than one mod"),
        "{printed}"
    );

    let info = run(&root, &["mod", "info", "alpha", "--game", &game, "--json"]);
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    let step_targets = info["step_targets"]
        .as_array()
        .expect("step targets in mod info");
    assert_eq!(step_targets.len(), 1);
    assert_eq!(step_targets[0]["file"], "alpha.oiv");
    assert_eq!(
        step_targets[0]["destination"],
        "common/data/ai/weapons.meta"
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
    let external = explained["external_matches"]
        .as_array()
        .expect("external matches");
    assert_eq!(external.len(), 1);
    let providers: Vec<&str> = external[0]["providers"]
        .as_array()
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
    assert_eq!(explained["external_matches"][0]["providers"][0], "delta");

    // The complete inventory also lists targets only one mod writes.
    let external = run(
        &root,
        &["assets", "targets", "--game", &game, "--external", "--json"],
    );
    let external: serde_json::Value =
        serde_json::from_slice(&external.stdout).expect("parse external assets");
    let inventory = external["targets"].as_array().expect("inventory");
    assert_eq!(inventory.len(), 2);
    let delta_only = inventory
        .iter()
        .find(|entry| entry["providers"][0] == "delta")
        .expect("delta-only target is listed");
    assert!(
        delta_only["target"]
            .as_str()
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
        from_alpha["targets"].as_array().expect("targets").len(),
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
    assert_eq!(by_name["targets"].as_array().expect("targets").len(), 1);

    let preflight = run(
        &root,
        &["preflight", "targets", "--game", &game, "--json", "--force"],
    );
    let preflight: serde_json::Value =
        serde_json::from_slice(&preflight.stdout).expect("parse preflight report");
    let warnings: Vec<&str> = preflight["warnings"]
        .as_array()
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
    let conflicts_item = gate["items"]
        .as_array()
        .expect("gate items")
        .iter()
        .find(|item| item["id"] == "conflicts")
        .expect("conflicts gate item");
    let detail = conflicts_item["detail"].as_str().expect("detail");
    assert!(
        detail.contains("shared external-tool target(s)"),
        "{detail}"
    );
    assert!(detail.contains("undecided"), "{detail}");
    assert_eq!(conflicts_item["status"], "attention", "{detail}");

    // Recording a choice silences the undecided warning and appears in reports.
    let target = "update/update.rpf::common/data/ai/weapons.meta";
    run(
        &root,
        &["step-choice", "targets", target, "alpha", "--game", &game],
    );
    let decided = run(&root, &["conflicts", "targets", "--game", &game, "--json"]);
    let decided: serde_json::Value =
        serde_json::from_slice(&decided.stdout).expect("parse decided conflicts");
    assert_eq!(decided["manual_step_targets"][0]["chosen"], "alpha");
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
    let resolved_warnings: Vec<&str> = resolved["warnings"]
        .as_array()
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
    assert!(undecided["manual_step_targets"][0].get("chosen").is_none());

    // The provider a file copy would keep (latest load order) can be recorded
    // in bulk; the preview changes nothing until --apply.
    let suggested = run(
        &root,
        &["step-suggest", "targets", "--game", &game, "--json"],
    );
    let suggested: serde_json::Value =
        serde_json::from_slice(&suggested.stdout).expect("parse step suggestions");
    assert_eq!(suggested["shared"], 1);
    assert_eq!(suggested["undecided"], 1);
    assert_eq!(suggested["applied"], 0);
    assert_eq!(suggested["suggestions"][0]["suggested"], "beta");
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
    assert_eq!(decided["manual_step_targets"][0]["chosen"], "beta");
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
    stale_profile["step_choices"] = serde_json::json!({
        "update/update.rpf::gone.meta": "alpha",
    });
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
    let findings: Vec<&str> = doctor["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter_map(|finding| finding["title"].as_str())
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
    let warnings: Vec<&str> = preflight["warnings"]
        .as_array()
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
fn conflicts_json_reports_shared_external_tool_targets_cases() -> Vec<(&'static str, &'static str, &'static str)>
{
    return vec![ ("alpha", "alpha.oiv", "weapons"), ("beta", "beta.oiv", "weapons"), ("gamma", "Uninstaller.oiv", "weapons"), ("delta", "delta.oiv", "pedmaterials"),];
}
#[test]
fn a_refused_prepare_run_takes_no_save_snapshot()
{
    let root = temp_root("refused-snapshot");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let saves = root.join("saves");
    fs::create_dir_all(&saves).expect("create saves");
    fs::write(saves.join("GTASAsf1.b"), b"save").expect("write save");
    let saves_flag = saves.display().to_string();

    // A profile whose mod config is missing blocks preflight before any copy.
    let missing = root.join("missing-mod.json");
    write_profile(&root, "blocked", "blocked", &missing);
    run_expect_failure(
        &root,
        &[
            "prepare-run",
            "blocked",
            "--save-root",
            &saves_flag,
            "--game",
            &game,
        ],
    );
    let backups = root.join(".sa-mod-manager").join("save-backups");
    let snapshots = fs::read_dir(&backups)
        .map(|entries| entries.filter_map(|entry| entry.ok()).count())
        .unwrap_or(0);
    assert_eq!(
        snapshots, 0,
        "a refused preflight must not consume save-snapshot retention"
    );

    // The same profile, once valid, prepares and takes exactly one snapshot.
    let source = root.join("sources").join("ok");
    make_payload(&source, "ok.txt");
    write_mod_config(&root, "ok", &source, "modloader/Ok", "modloader");
    let config = root
        .join(".sa-mod-manager")
        .join("mods")
        .join("ok")
        .join("mod.json");
    write_profile(&root, "blocked", "ok", &config);
    run(
        &root,
        &[
            "prepare-run",
            "blocked",
            "--save-root",
            &saves_flag,
            "--game",
            &game,
        ],
    );
    let snapshots = fs::read_dir(&backups)
        .map(|entries| entries.filter_map(|entry| entry.ok()).count())
        .unwrap_or(0);
    assert_eq!(
        snapshots, 1,
        "a prepared run takes its automatic snapshot"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}


#[test]
fn profile_patch_preview_counts_each_section_separately()
{
    // Both sections set `q`; the preview must report two changes, not let
    // identical line text in another section collapse them into one.
    let root = temp_root("patch-preview-sections");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    fs::create_dir_all(root.join("data")).expect("create data");
    let target = root.join("data").join("settings.ini");
    fs::write(&target, "[A]\nq=0\n[B]\nq=0\n").expect("write target");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    run(&root, &["profile-new", "p", "--game", &game]);
    for section in profile_patch_preview_counts_each_section_separately_cases()
    {
        run(
            &root,
            &[
                "profile-patch",
                "p",
                "data/settings.ini",
                "--op",
                "set-key",
                "--key",
                "q",
                "--value",
                "2",
                "--section",
                section,
                "--game",
                &game,
            ],
        );
    }
    let preview = run(
        &root,
        &[
            "profile-patches",
            "p",
            "--preview",
            "data/settings.ini",
            "--game",
            &game,
        ],
    );
    let text = String::from_utf8_lossy(&preview.stdout);
    assert!(text.contains("would add or change (2 line(s))"), "{text}");
    assert!(text.contains("would remove (2 line(s))"), "{text}");
    assert_eq!(text.matches("+ L").count(), 2, "{text}");
    assert_eq!(text.matches("- L").count(), 2, "{text}");
    fs::remove_dir_all(&root).expect("remove fixture");
}


/// Cases for `profile_patch_preview_counts_each_section_separately`, declared apart from the logic that reads them.
fn profile_patch_preview_counts_each_section_separately_cases() -> Vec<&'static str>
{
    return vec!["A", "B"];
}
#[cfg(windows)]
#[test]
fn a_launched_run_that_was_cleaned_up_is_not_recorded_as_still_deployed()
{
    // `prepare-run --launch` launches, waits and rolls the run back inside
    // the call; the CLI recorded the "prepared" deploy event only afterwards,
    // so the history ended in "prepared" and every reader of it (completion
    // evidence, the Steam shim's leftover-run warning) saw a run still in
    // place after a normal play session.
    let root = temp_root("launch-deploy-history");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &root.display().to_string()]);
    let source = root.join("sources").join("smoke");
    make_payload(&source, "smoke.txt");
    write_mod_config(&root, "smoke", &source, "modloader/SmokeMod", "modloader");
    let config = root
        .join(".sa-mod-manager")
        .join("mods")
        .join("smoke")
        .join("mod.json");
    let shell = std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string());
    let profile = serde_json::json!({
        "version": 1,
        "name": "smoke",
        "mods": [{"id": "smoke", "enabled": true, "load_order": 100, "config": config.display().to_string()}],
        "launch_executable": shell,
        "launch_args": ["/C", "exit 0"]
    });
    let profiles = root.join(".sa-mod-manager").join("profiles");
    fs::create_dir_all(&profiles).expect("create profiles");
    fs::write(profiles.join("smoke.json"), profile.to_string()).expect("write profile");

    run(
        &root,
        &["prepare-run", "smoke", "--launch", "--game", &root.display().to_string()],
    );

    assert!(
        !root.join("modloader").join("SmokeMod").join("smoke.txt").exists(),
        "the launched run was rolled back"
    );
    let history = fs::read_to_string(root.join(".sa-mod-manager").join("deploy-history.jsonl"))
        .expect("read deploy history");
    let kinds: Vec<String> = history
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter_map(|event| event["kind"].as_str().map(str::to_string))
        .collect();
    assert_eq!(
        kinds,
        vec!["prepared".to_string(), "rolled-back".to_string()],
        "the run was prepared, then rolled back"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_run_prepared_with_a_relative_game_folder_cleans_up_from_anywhere()
{
    // `--game .` typed in the game folder reached the journal as typed, so the
    // run recorded `.\modloader\...` destinations. Cleaning it up from any
    // other folder (the UI, a shortcut, another terminal) read them against
    // that folder and refused ("destination escapes game root"), leaving the
    // mod in the game.
    let root = temp_root("relative-game");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", "."]);
    let source = root.join("sources").join("relative");
    make_payload(&source, "relative.txt");
    write_mod_config(&root, "relative", &source, "modloader/Relative", "modloader");
    let config = root
        .join(".sa-mod-manager")
        .join("mods")
        .join("relative")
        .join("mod.json");
    write_profile(&root, "relative", "relative", &config);

    run(&root, &["prepare-run", "relative", "--game", "."]);
    let deployed = root.join("modloader").join("Relative").join("relative.txt");
    assert!(deployed.is_file(), "the run deployed the mod");
    let journal = latest_journal(&root);
    let elsewhere = root.parent().expect("the fixture sits in a folder");
    run(
        elsewhere,
        &[
            "cleanup-run",
            &journal.display().to_string(),
            "--game",
            &root.display().to_string(),
        ],
    );

    assert!(!deployed.exists(), "the run is cleaned up from another folder");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_game_folder_moved_with_its_mods_still_runs_them()
{
    // Profiles name their mods' configs, and configs their library sources, by
    // absolute paths into the state folder as it was. Once the game folder
    // moved (Steam's "move install folder", a new drive, a rename) every one
    // named the old place: each profile's run refused ("has no readable
    // mod.json") and every imported mod's source read as missing, though all
    // of it had moved along inside the game folder.
    let root = temp_root("moved-game");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("moving-mod.zip");
    write_zip(&package, &[("CLEO/moving.cs", b"script")]);
    run(&root, &["import", &package.display().to_string(), "--game", &game]);
    let config = root
        .join(".sa-mod-manager")
        .join("mods")
        .join("moving-mod")
        .join("mod.json");
    run(&root, &["profile-add", "moving", &config.display().to_string(), "--game", &game]);

    let moved = root.with_file_name(format!(
        "{}-moved",
        root.file_name().and_then(|name| name.to_str()).expect("fixture name")
    ));
    fs::rename(&root, &moved).expect("move the game folder");
    let game = moved.display().to_string();
    run(&moved, &["prepare-run", "moving", "--game", &game]);

    let deployed = moved.join("CLEO").join("moving.cs");
    assert_eq!(fs::read(&deployed).expect("the mod is deployed in the moved game"), b"script");
    let journal = latest_journal(&moved);
    run(&moved, &["cleanup-run", &journal.display().to_string(), "--game", &game]);
    assert!(!deployed.exists(), "the run is cleaned up");
    fs::remove_dir_all(&moved).expect("remove fixture");
}

#[test]
fn a_run_the_deploy_history_cannot_record_is_not_left_in_the_game()
{
    // A run prepared from the command line is tracked only by the deploy
    // history: it is how gc knows the run's journal and backups are still
    // needed. A history that could not be written was only warned about, so
    // the run stayed in the game folder untracked, and a later gc could prune
    // the originals its cleanup restores. A UI launch that cannot be tracked
    // is rolled back; so is this.
    let root = temp_root("untracked-run");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &root.display().to_string()]);
    let source = root.join("sources").join("untracked");
    make_payload(&source, "untracked.txt");
    write_mod_config(&root, "untracked", &source, "modloader/Untracked", "modloader");
    let config = root
        .join(".sa-mod-manager")
        .join("mods")
        .join("untracked")
        .join("mod.json");
    write_profile(&root, "untracked", "untracked", &config);
    // The history cannot be written: its path is a folder.
    fs::create_dir_all(root.join(".sa-mod-manager").join("deploy-history.jsonl"))
        .expect("block the deploy history");

    let failure = run_failing(
        &root,
        &["prepare-run", "untracked", "--game", &root.display().to_string()],
    );

    let message = String::from_utf8_lossy(&failure.stderr);
    assert!(message.contains("deploy history"), "{message}");
    assert!(
        !root.join("modloader").join("Untracked").join("untracked.txt").exists(),
        "the untracked run is rolled back"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_run_preview_says_a_package_awaiting_review_stops_the_run()
{
    // `plan-run` said a run skips a package awaiting review. The run refuses
    // the whole profile until the package is approved, and only skips it
    // when forced, so the preview sent the user to a run that never starts.
    let root = temp_root("review_preview");
    let game = root.display().to_string();
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &game]);
    let source = root.join("sources").join("held");
    make_payload(&source, "held.txt");
    write_mod_config(&root, "held", &source, "modloader/held", "modloader");
    let config = root.join(".sa-mod-manager").join("mods").join("held").join("mod.json");
    let mut document: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&config).expect("read mod.json")).expect("parse mod.json");
    document["review"] = serde_json::Value::String("needs-review".to_string());
    fs::write(&config, document.to_string()).expect("mark the package for review");
    write_profile(&root, "held", "held", &config);

    let preview = run(&root, &["plan-run", "held", "--game", &game]);
    run_expect_failure(&root, &["prepare-run", "held", "--game", &game]);

    let text = String::from_utf8_lossy(&preview.stdout);
    assert!(text.contains("awaiting review"), "{text}");
    assert!(!text.contains("the run skips them"), "{text}");
    assert!(text.contains("refuses"), "the preview says the run does not start: {text}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_mistyped_game_folder_is_refused_not_created()
{
    // `--game` named a folder that does not exist (a typo). The command made
    // it, with a state folder and the profile inside, and reported success,
    // so the profile never showed up in the real game.
    let root = temp_root("missing_game");
    let typo = root.join("Grand Theft Auto San Andres");

    let refused = run_expect_failure(&root, &["profile-new", "racing", "--game", &typo.display().to_string()]);

    assert!(!typo.exists(), "nothing is created for a folder that does not exist");
    let message = String::from_utf8_lossy(&refused.stderr);
    assert!(message.contains("not found"), "{message}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_file_the_game_changed_during_a_run_is_kept_and_the_run_cleaned_up()
{
    // Mods rewrite their own settings while the game runs: a CLEO script its
    // ini, ReShade its ReShade.ini and preset, ENB its enbseries.ini. Cleanup
    // compared every deployed file with the bytes the run copied and refused
    // on the first that differed, so after a play session the run stayed in
    // the game folder and every retry refused the same way. The changed bytes
    // now go to the trash, where `trash restore` gets them back, and the game
    // folder is restored.
    let root = temp_root("changed_during_run");
    let game = root.display().to_string();
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    fs::create_dir_all(root.join("CLEO")).expect("create the CLEO folder");
    fs::write(root.join("CLEO").join("tuner.ini"), b"original settings").expect("write the game's own ini");
    run(&root, &["init", "--game", &game]);
    let package = root.join("tuner.zip");
    write_zip(
        &package,
        &[
            ("CLEO/tuner.cs", b"script"),
            ("CLEO/tuner.ini", b"mod defaults"),
            ("CLEO/extra.ini", b"extra defaults"),
        ],
    );
    run(&root, &["import", &package.display().to_string(), "--game", &game]);
    let config = root.join(".sa-mod-manager").join("mods").join("tuner").join("mod.json");
    run(&root, &["profile-add", "tuner", &config.display().to_string(), "--game", &game]);
    run(&root, &["prepare-run", "tuner", "--game", &game]);
    let replaced = root.join("CLEO").join("tuner.ini");
    let created = root.join("CLEO").join("extra.ini");
    assert_eq!(fs::read(&replaced).expect("the run deployed the ini"), b"mod defaults");
    fs::write(&replaced, b"settings saved in game").expect("the game rewrites the replaced ini");
    fs::write(&created, b"extra saved in game").expect("the game rewrites the created ini");

    let journal = latest_journal(&root);
    run(&root, &["cleanup-run", &journal.display().to_string(), "--game", &game]);

    assert_eq!(fs::read(&replaced).expect("the original is back"), b"original settings");
    assert!(!created.exists(), "the file the run created is removed");
    assert!(!root.join("CLEO").join("tuner.cs").exists(), "the run is cleaned up");
    let listing = run(&root, &["trash", "list", "--json", "--game", &game]);
    let batches: serde_json::Value = serde_json::from_slice(&listing.stdout).expect("parse the trash listing");
    let mut kept = Vec::new();
    for batch in batches.as_array().expect("a list of batches")
    {
        let folder = PathBuf::from(batch["path"].as_str().expect("a batch path"));
        for entry in batch["entries"].as_array().expect("batch entries")
        {
            let trashed = folder.join(entry["trashed"].as_str().expect("a trashed path"));
            kept.push(fs::read(trashed).expect("read a kept file"));
        }
    }
    kept.sort();
    assert_eq!(kept, vec![b"extra saved in game".to_vec(), b"settings saved in game".to_vec()]);
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn launch_arguments_end_where_the_game_option_follows_them()
{
    // Every command takes `--game <path>` at the end; `profile-args` took
    // everything after the profile name as a launch argument, so
    // `profile-args racing -windowed --game <path>` gave the game
    // `--game <path>` as arguments and edited the profile of whatever game
    // was the default. `--` still passes what follows verbatim.
    let root = temp_root("profile_args_game");
    let game = root.display().to_string();
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &game]);
    run(&root, &["profile-new", "racing", "--game", &game]);
    let read_args = || {
        let path = root.join(".sa-mod-manager").join("profiles").join("racing.json");
        let profile: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(path).expect("read profile")).expect("parse profile");
        return profile["launch_args"].clone();
    };

    run(&root, &["profile-args", "racing", "-windowed", "-fps", "60", "--game", &game]);
    assert_eq!(read_args(), serde_json::json!(["-windowed", "-fps", "60"]));

    run(&root, &["profile-args", "--game", &game, "racing", "--", "-windowed", "--game", "x"]);
    assert_eq!(read_args(), serde_json::json!(["-windowed", "--game", "x"]), "after `--` every word is the game's");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn cleanup_run_given_an_install_journal_still_refuses_a_changed_file()
{
    // A run's cleanup keeps a file the game changed during play in the trash
    // and restores the game. `cleanup-run` applied that to any journal, so a
    // permanent install's journal given to it by mistake was rolled back over
    // an edit made since the install (the edit moved to the trash), where
    // `rollback` refuses: an install or edit since owns the file.
    let root = temp_root("cleanup_install_journal");
    let game = root.display().to_string();
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &game]);
    let package = root.join("permanent.zip");
    write_zip(&package, &[("CLEO/permanent.cs", b"installed")]);
    run(&root, &["install", &package.display().to_string(), "--permanent", "--game", &game]);
    let installed = root.join("CLEO").join("permanent.cs");
    assert_eq!(fs::read(&installed).expect("installed"), b"installed");
    fs::write(&installed, b"edited since").expect("edit the installed file");

    let journal = latest_journal(&root);
    let refused = run_expect_failure(&root, &["cleanup-run", &journal.display().to_string(), "--game", &game]);

    let message = String::from_utf8_lossy(&refused.stderr);
    assert!(message.contains("rollback conflict"), "{message}");
    assert_eq!(fs::read(&installed).expect("still there"), b"edited since", "the edit is untouched");
    fs::remove_dir_all(&root).expect("remove fixture");
}
