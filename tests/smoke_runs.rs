//! End-to-end smoke tests for the mutating run path. They use the real binary
//! against temporary game folders, so activation/journal/cleanup regressions are
//! caught without touching a real install.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn binary() -> &'static str
{
    return env!("CARGO_BIN_EXE_sa-mod-manager");
}

fn temp_root(name: &str) -> PathBuf
{
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-smoke-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0)
    ));
    if root.exists()
    {
        fs::remove_dir_all(&root).expect("clear fixture");
    }
    fs::create_dir_all(&root).expect("create fixture");
    return root;
}

fn run(root: &Path, args: &[&str]) -> Output
{
    let mut command = Command::new(binary());
    command.current_dir(root);
    command.args(args);
    let output = command.output().expect("run sa-mod-manager");
    assert!(
        output.status.success(),
        "command {:?} failed\nstdout:\n{}\nstderr:\n{}",
        args,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    return output;
}

fn latest_journal(root: &Path) -> PathBuf
{
    let journals = root.join(".sa-mod-manager").join("journals");
    let mut paths: Vec<PathBuf> = fs::read_dir(&journals)
        .expect("read journals")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("journal"))
        .collect();
    paths.sort();
    return paths.pop().expect("a journal was written");
}

fn write_profile(root: &Path, name: &str, mod_id: &str, config: &Path)
{
    write_profile_with_skip(root, name, mod_id, config, &[]);
}

fn write_profile_with_skip(
    root: &Path,
    name: &str,
    mod_id: &str,
    config: &Path,
    skip_files: &[&str],
)
{
    let profiles = root.join(".sa-mod-manager").join("profiles");
    fs::create_dir_all(&profiles).expect("create profiles");
    let mut document = serde_json::json!({
        "version": 1,
        "name": name,
        "game_root": root.display().to_string(),
        "mods": [{
            "id": mod_id,
            "enabled": true,
            "load_order": 100,
            "config": config.display().to_string(),
        }]
    });
    if !skip_files.is_empty()
    {
        document["skip_files"] = serde_json::json!(skip_files);
    }
    fs::write(
        profiles.join(format!("{name}.json")),
        serde_json::to_string_pretty(&document).expect("serialize profile"),
    )
    .expect("write profile");
}

fn write_mod_config(
    root: &Path,
    mod_id: &str,
    source: &Path,
    target: &str,
    kind: &str,
)
{
    let dir = root.join(".sa-mod-manager").join("mods").join(mod_id);
    fs::create_dir_all(&dir).expect("create mod dir");
    let document = serde_json::json!({
        "version": 1,
        "id": mod_id,
        "package": source.display().to_string(),
        "source_root": source.display().to_string(),
        "enabled": true,
        "install_roots": [{
            "source": "payload",
            "target": target,
            "kind": kind,
            "enabled": true,
            "optional": false
        }]
    });
    fs::write(
        dir.join("mod.json"),
        serde_json::to_string_pretty(&document).expect("serialize mod"),
    )
    .expect("write mod config");
}

fn make_payload(source: &Path, file_name: &str)
{
    fs::create_dir_all(source.join("payload")).expect("create source");
    fs::write(source.join("payload").join(file_name), b"payload").expect("write payload");
}

fn write_zip(path: &Path, entries: &[(&str, &[u8])])
{
    use std::io::Write;
    let file = fs::File::create(path).expect("create package");
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default();
    for (name, contents) in entries
    {
        zip.start_file(*name, options).expect("start zip entry");
        zip.write_all(contents).expect("write zip entry");
    }
    zip.finish().expect("finish package");
}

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
    std::thread::sleep(std::time::Duration::from_millis(1100));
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

    // Clean newest first, then the activation run.
    let mut journals: Vec<PathBuf> = fs::read_dir(root.join(".sa-mod-manager").join("journals"))
        .expect("journals")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .collect();
    journals.sort();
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
    assert_eq!(patched, "[health]\nmax=999\narmor=100\n");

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

#[test]
fn file_winner_override_beats_later_load_order()
{
    let root = temp_root("winner");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &root.display().to_string()]);
    let source_a = root.join("sources").join("a");
    let source_b = root.join("sources").join("b");
    for (source, content) in [(&source_a, "from-a"), (&source_b, "from-b")]
    {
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
fn conflicts_diff_reports_lines_for_every_text_conflict()
{
    let root = temp_root("conflict-diff");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &root.display().to_string()]);
    let source_a = root.join("sources").join("a");
    let source_b = root.join("sources").join("b");
    for source in [&source_a, &source_b]
    {
        fs::create_dir_all(source.join("payload")).expect("create source");
    }
    fs::write(
        source_a.join("payload").join("settings.ini"),
        "[GENERAL]\nquality=1\n",
    )
    .expect("write payload");
    fs::write(
        source_b.join("payload").join("settings.ini"),
        "[GENERAL]\nquality=2\n",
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
    assert!(printed.contains("b beats a on 1 file(s)"), "{printed}");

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
fn conflicts_diff_separates_identical_copies()
{
    let root = temp_root("conflict-identical");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &root.display().to_string()]);
    let source_a = root.join("sources").join("a");
    let source_b = root.join("sources").join("b");
    for source in [&source_a, &source_b]
    {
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
    for id in ["first", "second"]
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
    assert_eq!(report["version"], "1.2");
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
    for (id, file, destination) in [
        ("alpha", "alpha.oiv", "weapons"),
        ("beta", "beta.oiv", "weapons"),
        ("gamma", "Uninstaller.oiv", "weapons"),
        ("delta", "delta.oiv", "pedmaterials"),
    ]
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

/// An AES-encrypted package exercises the password path end to end: without a
/// password the error names the flags (F57), and with `--password-file` the
/// manager extracts through 7-Zip. The committed fixture is an AES-256 zip;
/// extraction requires 7-Zip, which the manager already depends on for .7z/.rar
/// packages.
#[test]
fn an_encrypted_package_needs_the_password_flags()
{
    let root = temp_root("encrypted");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("encrypted-package.zip");
    let package = package.to_str().expect("fixture path");

    let failure = run_expect_failure(&root, &["import", package, "--game", &game]);
    let message = String::from_utf8_lossy(&failure.stderr);
    assert!(message.contains("password-protected"), "{message}");
    assert!(message.contains("--password-file"), "{message}");

    let password_file = root.join("password.txt");
    fs::write(&password_file, "stress-pw\n").expect("write password");
    run(
        &root,
        &[
            "import",
            package,
            "--game",
            &game,
            "--password-file",
            password_file.to_str().expect("password path"),
        ],
    );
    let listed = run(&root, &["mod", "list", "--json", "--game", &game]);
    let listed: serde_json::Value =
        serde_json::from_slice(&listed.stdout).expect("parse mods");
    assert_eq!(listed.as_array().expect("mods list").len(), 1);
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// The NaturalVision-shaped package (stress batch 23) imports as manual
/// OpenIV steps: cumulative installer parts, an INSTALL/UNINSTALL pair, and
/// density choice folders recorded as options.
#[test]
fn naturalvision_style_package_imports_as_manual_openiv_steps()
{
    let root = temp_root("naturalvision-import");
    fs::write(root.join("GTA5.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("nve.zip");
    write_zip(
        &package,
        &[
            ("NV Installer - PART ONE.oiv", b"PK"),
            ("NV Installer - PART TWO.oiv", b"PK"),
            (
                "Optional Add-Ons/13. Darker Nights/INSTALL - Darker Nights.oiv",
                b"PK",
            ),
            (
                "Optional Add-Ons/13. Darker Nights/UNINSTALL - Darker Nights.oiv",
                b"PK",
            ),
            (
                "Optional Add-Ons/12. Trash Modifier/Default Trash Density/INSTALL - Default Trash Density.oiv",
                b"PK",
            ),
            (
                "Optional Add-Ons/12. Trash Modifier/More Trash Density/INSTALL - More Trash Density.oiv",
                b"PK",
            ),
        ],
    );
    run(&root, &["import", &package.display().to_string(), "--game", &game]);

    let info = run(&root, &["mod", "info", "nve", "--game", &game, "--json"]);
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    assert_eq!(info["shape"], "mixed");
    assert_eq!(info["roots"].as_array().expect("roots").len(), 0);
    let payloads = info["manual_payloads"]
        .as_array()
        .expect("manual payloads");
    let payload = |suffix: &str| {
        payloads
            .iter()
            .find(|payload| {
                payload["path"]
                    .as_str()
                    .map(|path| path.ends_with(suffix))
                    .unwrap_or(false)
            })
            .expect("payload listed")
    };
    assert_eq!(payloads.len(), 6);
    assert_eq!(payload("PART ONE.oiv")["tool"], "OpenIV");
    assert_eq!(payload("PART TWO.oiv")["tool"], "OpenIV");
    assert!(
        payload("PART ONE.oiv").get("choice_group").is_none(),
        "installer parts are cumulative, not a choice"
    );
    assert_eq!(payload("UNINSTALL - Darker Nights.oiv")["tool"], "uninstall");
    let options: Vec<&str> = info["available_options"]
        .as_array()
        .expect("options")
        .iter()
        .filter_map(|option| option.as_str())
        .collect();
    assert!(options.contains(&"Optional Add-Ons"));
    assert!(options
        .iter()
        .any(|option| option.contains("Default Trash Density")));
    assert!(options
        .iter()
        .any(|option| option.contains("More Trash Density")));
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// The DriveV-shaped package (stress batch 23's optional block) imports as
/// manual steps: an Install/Uninstall `.oiv` pair, a readme-declared archive
/// destination for the traffic data, its originals under `Uninstall/`, and a
/// FiveM resource that no rule recognises.
#[test]
fn drivev_style_package_imports_as_manual_archive_steps()
{
    let root = temp_root("drivev-import");
    fs::write(root.join("GTA5.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("drivev.zip");
    write_zip(
        &package,
        &[
            ("Install.oiv", b"PK"),
            ("Uninstall.oiv", b"PK"),
            ("FiveM/vehicles.meta", b"<xml/>"),
            ("FiveM/__resource.lua", b"resource"),
            ("Optional Traffic Edits/popcycle.dat", b"traffic"),
            (
                "Optional Traffic Edits/Uninstall/popcycle.dat",
                b"original",
            ),
            (
                "Installation readme.txt",
                b"Optional Traffic Edits installation path : Mods/Update/update.rpf/common/data/\n",
            ),
        ],
    );
    run(&root, &["import", &package.display().to_string(), "--game", &game]);

    let info = run(&root, &["mod", "info", "drivev", "--game", &game, "--json"]);
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    assert_eq!(info["roots"].as_array().expect("roots").len(), 0);
    let payloads = info["manual_payloads"]
        .as_array()
        .expect("manual payloads");
    let payload = |suffix: &str| {
        payloads
            .iter()
            .find(|payload| {
                payload["path"]
                    .as_str()
                    .map(|path| path.ends_with(suffix))
                    .unwrap_or(false)
            })
            .expect("payload listed")
    };
    assert_eq!(payloads.len(), 5);
    assert_eq!(payload("Install.oiv")["tool"], "OpenIV");
    assert_eq!(payload("Uninstall.oiv")["tool"], "uninstall");
    assert_eq!(
        payload("Optional Traffic Edits/popcycle.dat")["tool"],
        "OpenIV",
        "the readme destination makes the traffic file an archive step"
    );
    let evidence = payload("Optional Traffic Edits/popcycle.dat")["readme_evidence"]
        .as_str()
        .expect("readme evidence");
    assert!(evidence.contains("Installation readme.txt line 1"), "{evidence}");
    assert!(evidence.contains("Mods/Update/update.rpf/common/data/"), "{evidence}");
    assert_eq!(
        payload("Optional Traffic Edits/Uninstall/popcycle.dat")["tool"],
        "uninstall",
        "the originals under Uninstall/ are removal steps"
    );
    assert_eq!(payload("FiveM")["tool"], "manual placement");
    let options: Vec<&str> = info["available_options"]
        .as_array()
        .expect("options")
        .iter()
        .filter_map(|option| option.as_str())
        .collect();
    assert!(options.contains(&"Optional Traffic Edits"));
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// The SR2 no-intro shape (stress batch 6, F14): a `videos/` payload with no
/// install rule imports as a named manual-placement step instead of an empty
/// mod, and the readme's vague "copy" instruction does not become a root.
#[test]
fn saints_row_2_unrecognised_payload_imports_as_manual_placement()
{
    let root = temp_root("sr2-no-intro");
    fs::write(root.join("SR2_pc.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("no-intro.zip");
    write_zip(
        &package,
        &[
            ("videos/sr2_logo.bik", b"video"),
            (
                "readme.txt",
                b"Replaces the intro videos. Copy them over your install.
",
            ),
        ],
    );
    run(&root, &["import", &package.display().to_string(), "--game", &game]);

    let info = run(&root, &["mod", "info", "no-intro", "--game", &game, "--json"]);
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    assert_eq!(info["roots"].as_array().expect("roots").len(), 0);
    let payloads = info["manual_payloads"]
        .as_array()
        .expect("manual payloads");
    assert_eq!(payloads.len(), 1);
    assert_eq!(payloads[0]["path"], "videos");
    assert_eq!(payloads[0]["tool"], "manual placement");
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// The SR3-shaped loose-override package (stress batch 7, F45) installs its
/// `.xtbl`/`.str2_pc` files to the install folder and treats the two hair
/// delivery folders as alternatives instead of manual steps.
#[test]
fn saints_row_3_loose_overrides_import_as_game_root_content()
{
    let root = temp_root("sr3-loose");
    fs::write(root.join("SaintsRowTheThird.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("female-nude.zip");
    write_zip(
        &package,
        &[
            ("customization_default_items.xtbl", b"table"),
            ("Female Player.str2_pc", b"str2"),
            ("Pubic Hair/customize_player.asm_pc", b"asm"),
            ("Pubic Hair/Female Hair.str2_pc", b"str2"),
            ("Waxed/customize_player.asm_pc", b"asm"),
            ("Waxed/Female Hair.str2_pc", b"str2"),
            (
                "readme.txt",
                b"Move the STR2_PC and XTBL files into the install folder and pick one hair option.
",
            ),
        ],
    );
    run(&root, &["import", &package.display().to_string(), "--game", &game]);

    let info = run(
        &root,
        &["mod", "info", "female-nude", "--game", &game, "--json"],
    );
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    let roots = info["roots"].as_array().expect("roots");
    assert_eq!(roots.len(), 2);
    let sources: Vec<&str> = roots
        .iter()
        .filter_map(|root| root["source"].as_str())
        .collect();
    assert!(sources.contains(&"customization_default_items.xtbl"));
    assert!(sources.contains(&"Female Player.str2_pc"));
    assert!(
        roots.iter().all(|root| root["target"] == "."),
        "loose overrides land in the install folder"
    );
    assert_eq!(
        info["manual_payloads"].as_array().expect("payloads").len(),
        0,
        "known loose formats are content, not manual steps"
    );
    let options: Vec<&str> = info["available_options"]
        .as_array()
        .expect("options")
        .iter()
        .filter_map(|option| option.as_str())
        .collect();
    assert!(options.iter().any(|option| option.starts_with("Pubic Hair/")));
    assert!(options.iter().any(|option| option.starts_with("Waxed/")));
    let notes: Vec<&str> = info["notes"]
        .as_array()
        .expect("notes")
        .iter()
        .filter_map(|note| note.as_str())
        .collect();
    assert!(
        notes.iter().any(|note| note.contains("treated as alternatives")),
        "{notes:?}"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// A Fluffy Manager-shaped archive (the DMC5 manager's layout) carries its
/// `modinfo.ini` as package metadata through the real import pipeline; the
/// archive is reproduced on a GTA V root because DMC5 itself waits for an
/// adapter.
#[test]
fn fluffy_shaped_archive_imports_with_modinfo_metadata()
{
    let root = temp_root("fluffy-import");
    fs::write(root.join("GTA5.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("pink-sherry.zip");
    write_zip(
        &package,
        &[
            (
                "PinkSherry/modinfo.ini",
                b"name: Pink Sherry
version: v1.0
author: Someone
screenshot: SS.png
",
            ),
            ("PinkSherry/natives/x64/test.tex", b"texture"),
            ("PinkSherry/SS.png", b"PNG"),
        ],
    );
    run(&root, &["import", &package.display().to_string(), "--game", &game]);

    let info = run(
        &root,
        &["mod", "info", "pink-sherry", "--game", &game, "--json"],
    );
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    assert_eq!(info["shape"], "wrapper-folder");
    let metadata = info["package_metadata"]
        .as_array()
        .expect("package metadata")
        .iter()
        .find(|metadata| metadata["format"] == "fluffy-modinfo")
        .expect("modinfo is package metadata");
    assert_eq!(metadata["name"], "Pink Sherry");
    assert_eq!(metadata["version"], "v1.0");
    assert_eq!(metadata["screenshot"], "SS.png");
    assert_eq!(metadata["source"], "PinkSherry/modinfo.ini");
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// A loose GTA V .asi plugin lands at the game root (ScriptHookV loads there).
#[test]
fn gta_v_root_asi_lands_at_the_game_root()
{
    let root = temp_root("gta-v-asi");
    fs::write(root.join("GTA5.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("asi-mod.zip");
    write_zip(&package, &[("Mod.asi", b"asi")]);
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
    assert!(root.join("Mod.asi").is_file());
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
    assert!(!root.join("Mod.asi").exists());
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// A GTA V LML package keeps its lml/<Mod>/... tree instead of flattening.
#[test]
fn gta_v_lml_overlay_keeps_its_tree()
{
    let root = temp_root("gta-v-lml");
    fs::write(root.join("GTA5.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("lml-mod.zip");
    write_zip(&package, &[("lml/MyMod/data/tune.dat", b"data")]);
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
    let expected = root
        .join("lml")
        .join("MyMod")
        .join("data")
        .join("tune.dat");
    assert!(expected.is_file(), "LML tree was flattened");
    assert!(!root.join("lml").join("data").join("tune.dat").exists());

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
    assert!(!expected.exists());
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// Saints Row 2 mods live under the game-root Mods/ folder; adoption must
/// reference those folders in place.
#[test]
fn saints_row2_adopt_cli_creates_identity_roots()
{
    let root = temp_root("sr2-adopt");
    fs::write(root.join("SR2_pc.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    fs::create_dir_all(root.join("Mods").join("MyTextureMod")).expect("create mods");
    fs::write(
        root.join("Mods").join("MyTextureMod").join("a.xtbl"),
        b"x",
    )
    .expect("write mod file");
    // Juiced core content is patch data, not an adoptable user mod.
    fs::create_dir_all(root.join("Mods").join("JUICED - Textures")).expect("create core");
    fs::write(
        root.join("Mods").join("JUICED - Textures").join("core.xtbl"),
        b"core",
    )
    .expect("write core file");
    // A user mod whose name merely starts with "Juiced" is still a mod.
    fs::create_dir_all(root.join("Mods").join("JuicedFix")).expect("create mods");
    fs::write(root.join("Mods").join("JuicedFix").join("fix.xtbl"), b"fix")
        .expect("write mod file");

    run(
        &root,
        &[
            "adopt",
            "--apply",
            "--profile",
            "adopted-sr2",
            "--game",
            &game,
        ],
    );

    let profile_path = root
        .join(".sa-mod-manager")
        .join("profiles")
        .join("adopted-sr2.json");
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
    assert!(targets
        .iter()
        .any(|target| target == "Mods/MyTextureMod"));
    assert!(targets.iter().any(|target| target == "Mods/JuicedFix"));
    // Juiced core folders stay out of the adopted profile.
    assert!(!targets
        .iter()
        .any(|target| target.starts_with("Mods/JUICED")));
    assert!(!targets.iter().any(|target| target.starts_with("modloader/")));
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// An SR2 package carrying Mods/<mod>/ must keep that tree so Juiced loads it.
#[test]
fn saints_row2_mods_archive_keeps_the_mods_tree()
{
    let root = temp_root("sr2-mods");
    fs::write(root.join("SR2_pc.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("mods-mod.zip");
    write_zip(
        &package,
        &[
            ("Mods/MyMod/textures/a.xtbl", b"x"),
            ("Mods/MyMod/readme.txt", b"readme"),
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
    let document: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&config).expect("read config"))
            .expect("parse config");
    let mod_id = document["id"].as_str().expect("mod id").to_string();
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
    let expected = root
        .join("Mods")
        .join("MyMod")
        .join("textures")
        .join("a.xtbl");
    assert!(expected.is_file(), "SR2 Mods tree was not preserved");
    assert!(!root.join("textures").join("a.xtbl").exists());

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
    assert!(!expected.exists());
    fs::remove_dir_all(&root).expect("remove fixture");
}

fn run_expect_failure(root: &Path, args: &[&str]) -> Output
{
    let mut command = Command::new(binary());
    command.current_dir(root);
    command.args(args);
    let output = command.output().expect("run sa-mod-manager");
    assert!(
        !output.status.success(),
        "command {:?} unexpectedly succeeded\nstdout:\n{}\nstderr:\n{}",
        args,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    return output;
}

/// A Saints Row 2 .vpp_pc package must be review-gated: no run until approved,
/// then it materializes and cleans up.
#[test]
fn saints_row2_vpp_package_requires_review_before_it_runs()
{
    let root = temp_root("sr2-vpp-review");
    fs::write(root.join("SR2_pc.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("archive-mod.zip");
    write_zip(&package, &[("anims.vpp_pc", b"vpp")]);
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

    let blocked = run_expect_failure(
        &root,
        &["prepare-run", "default", "--game", &game],
    );
    let message = String::from_utf8_lossy(&blocked.stderr).to_string();
    assert!(
        message.contains("review") || message.contains("img-pack"),
        "unexpected refusal: {message}"
    );
    assert!(!root.join("anims.vpp_pc").exists());

    run(&root, &["review", &mod_id, "approved", "--game", &game]);
    run(&root, &["prepare-run", "default", "--game", &game]);
    assert!(root.join("anims.vpp_pc").is_file());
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
    assert!(!root.join("anims.vpp_pc").exists());
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// A legacy SR3 package that ships packfiles/pc content keeps that tree and is
/// review-gated as an archive replacement.
#[test]
fn saints_row3_packfiles_archive_keeps_its_tree()
{
    let root = temp_root("sr3-packfiles");
    fs::write(root.join("SaintsRowTheThird.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("archive-mod.zip");
    write_zip(&package, &[("packfiles/pc/cache/mod.vpp_pc", b"vpp")]);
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
    run_expect_failure(&root, &["prepare-run", "default", "--game", &game]);
    assert!(!root.join("packfiles").join("pc").join("cache").join("mod.vpp_pc").exists());

    run(&root, &["review", &mod_id, "approved", "--game", &game]);
    run(&root, &["prepare-run", "default", "--game", &game]);
    let expected = root
        .join("packfiles")
        .join("pc")
        .join("cache")
        .join("mod.vpp_pc");
    assert!(expected.is_file(), "SR3 packfiles tree was flattened");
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
    assert!(!expected.exists());
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// Remastered keeps its archives in cache/; a package replacing one must keep
/// that folder, not flatten into the game root.
#[test]
fn saints_row3_remastered_cache_archive_keeps_its_folder()
{
    let root = temp_root("sr3r-cache");
    fs::write(root.join("SRTTR.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("cache-mod.zip");
    write_zip(&package, &[("cache/characters.vpp_pc", b"vpp")]);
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
    run_expect_failure(&root, &["prepare-run", "default", "--game", &game]);
    run(&root, &["review", &mod_id, "approved", "--game", &game]);
    run(&root, &["prepare-run", "default", "--game", &game]);

    let in_cache = root.join("cache").join("characters.vpp_pc");
    assert!(in_cache.is_file(), "cache/ was flattened into the game root");
    assert!(!root.join("characters.vpp_pc").exists());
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
    assert!(!in_cache.exists());
    fs::remove_dir_all(&root).expect("remove fixture");
}

fn write_two_mod_profile(root: &Path, name: &str, first: &str, second: &str)
{
    let profiles = root.join(".sa-mod-manager").join("profiles");
    fs::create_dir_all(&profiles).expect("create profiles");
    let config = root.join("mod-config.json");
    let document = serde_json::json!({
        "version": 1,
        "name": name,
        "game_root": root.display().to_string(),
        "mods": [
            {"id": first, "enabled": true, "load_order": 0, "config": config.display().to_string()},
            {"id": second, "enabled": true, "load_order": 1, "config": config.display().to_string()},
        ]
    });
    fs::write(
        profiles.join(format!("{name}.json")),
        serde_json::to_string_pretty(&document).expect("serialize profile"),
    )
    .expect("write profile");
}

#[test]
fn loot_order_import_applies_rules_and_reports_a_missing_target()
{
    let root = temp_root("loot-import");
    write_two_mod_profile(&root, "loot", "extension_mod", "base_mod");
    let userlist = root.join("userlist.yaml");
    fs::write(
        &userlist,
        "plugins:\n  - name: 'extension_mod'\n    after: ['base_mod']\n    req: ['absent_mod']\n",
    )
    .expect("write userlist");
    let output = run(
        &root,
        &[
            "load-order",
            "loot",
            "--game",
            root.to_str().expect("fixture path"),
            "--import-loot",
            userlist.to_str().expect("userlist path"),
            "--apply",
            "--json",
        ],
    );
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse LOOT import report");
    assert_eq!(report["applied"], true);
    assert_eq!(report["order"][0]["id"], "base_mod");
    assert_eq!(report["order"][1]["id"], "extension_mod");
    let statuses: Vec<&str> = report["constraints"]
        .as_array()
        .expect("constraints list")
        .iter()
        .map(|constraint| constraint["status"].as_str().expect("status"))
        .collect();
    assert!(statuses.contains(&"applied"));
    assert!(statuses.contains(&"missing-mod"));
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn order_export_writes_tool_lists_and_round_trips_through_mo2()
{
    let root = temp_root("order-export");
    write_two_mod_profile(&root, "export", "low_mod", "high_mod");
    let game = root.to_str().expect("fixture path");
    let mo2_path = root.join("modlist.txt");
    let output = run(
        &root,
        &[
            "load-order",
            "export",
            "--game",
            game,
            "--export-list",
            mo2_path.to_str().expect("modlist path"),
            "--mo2",
            "--json",
        ],
    );
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse export report");
    assert_eq!(report["format"], "mo2");
    assert_eq!(report["enabled"], 2);
    let exported = fs::read_to_string(&mo2_path).expect("read modlist");
    assert_eq!(exported, "+high_mod\r\n+low_mod");

    // A scrambled MO2 list imports with its top entry as highest priority.
    let scrambled = root.join("scrambled.txt");
    fs::write(&scrambled, "+low_mod\n+high_mod\n").expect("write scrambled list");
    run(
        &root,
        &[
            "load-order",
            "export",
            "--game",
            game,
            "--import-list",
            scrambled.to_str().expect("scrambled path"),
            "--mo2",
        ],
    );
    run(
        &root,
        &[
            "load-order",
            "export",
            "--game",
            game,
            "--export-list",
            mo2_path.to_str().expect("modlist path"),
            "--mo2",
        ],
    );
    let text = fs::read_to_string(&mo2_path).expect("read modlist");
    assert_eq!(text, "+low_mod\r\n+high_mod");

    // Re-importing the original export restores the original order.
    let original = root.join("original.txt");
    fs::write(&original, exported.as_bytes()).expect("write original list");
    run(
        &root,
        &[
            "load-order",
            "export",
            "--game",
            game,
            "--import-list",
            original.to_str().expect("original path"),
            "--mo2",
        ],
    );
    run(
        &root,
        &[
            "load-order",
            "export",
            "--game",
            game,
            "--export-list",
            mo2_path.to_str().expect("modlist path"),
            "--mo2",
        ],
    );
    let text = fs::read_to_string(&mo2_path).expect("read modlist");
    assert_eq!(text, "+high_mod\r\n+low_mod");

    // Bethesda-style export lists enabled mods in ascending load order.
    let plugins_path = root.join("plugins.txt");
    run(
        &root,
        &[
            "load-order",
            "export",
            "--game",
            game,
            "--export-list",
            plugins_path.to_str().expect("plugins path"),
        ],
    );
    let text = fs::read_to_string(&plugins_path).expect("read plugin list");
    assert_eq!(text, "*low_mod\r\n*high_mod");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn configs_lists_key_value_configs_with_setting_counts()
{
    let root = temp_root("configs");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let state = root.join(".sa-mod-manager");
    let mut configs = Vec::new();
    for (id, files) in [
        ("alpha", [("settings.ini", "[A]\nK=1\n"), ("readme.txt", "docs")]),
        ("beta", [("settings.ini", "[A]\nK=2\n"), ("extra.cfg", "[B]\nX=1\nY=2\n")]),
    ]
    {
        let source = root.join("sources").join(id);
        fs::create_dir_all(&source).expect("create source");
        for (name, text) in files
        {
            fs::write(source.join(name), text).expect("write file");
        }
        let dir = state.join("mods").join(id);
        fs::create_dir_all(&dir).expect("create mod dir");
        let config_path = dir.join("mod.json");
        let document = serde_json::json!({
            "version": 1,
            "id": id,
            "package": source.display().to_string(),
            "source_root": source.display().to_string(),
            "enabled": true,
            "install_roots": [{
                "source": ".",
                "target": ".",
                "kind": "direct",
                "enabled": true,
                "optional": false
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
        "name": "configs",
        "game_root": root.display().to_string(),
        "mods": [
            {"id": "alpha", "enabled": true, "load_order": 100, "config": configs[0].display().to_string()},
            {"id": "beta", "enabled": true, "load_order": 200, "config": configs[1].display().to_string()},
        ]
    });
    fs::write(
        state.join("profiles").join("configs.json"),
        serde_json::to_string_pretty(&profile).expect("serialize profile"),
    )
    .expect("write profile");

    let listed = run(&root, &["configs", "configs", "--game", &game, "--json"]);
    let listed: serde_json::Value =
        serde_json::from_slice(&listed.stdout).expect("parse configs");
    let entries = listed.as_array().expect("configs list");
    assert_eq!(entries.len(), 2);
    let settings = entries
        .iter()
        .find(|entry| entry["target"] == "settings.ini")
        .expect("settings.ini listed");
    assert_eq!(settings["settings"], 1);
    let providers: Vec<&str> = settings["providers"]
        .as_array()
        .expect("providers")
        .iter()
        .filter_map(|provider| provider.as_str())
        .collect();
    assert_eq!(providers, vec!["alpha", "beta"]);
    let extra = entries
        .iter()
        .find(|entry| entry["target"] == "extra.cfg")
        .expect("extra.cfg listed");
    assert_eq!(extra["settings"], 2);

    let alpha_only = run(
        &root,
        &[
            "configs", "configs", "--game", &game, "--from", "alpha", "--json",
        ],
    );
    let alpha_only: serde_json::Value =
        serde_json::from_slice(&alpha_only.stdout).expect("parse alpha configs");
    assert_eq!(alpha_only.as_array().expect("alpha list").len(), 1);
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn mo2_import_applies_activation_markers()
{
    let root = temp_root("order-activation");
    write_two_mod_profile(&root, "act", "low_mod", "high_mod");
    let list = root.join("modlist.txt");
    fs::write(&list, "-low_mod
+high_mod
").expect("write list");
    let game = root.to_str().expect("fixture path");
    let output = run(
        &root,
        &[
            "load-order",
            "act",
            "--game",
            game,
            "--import-list",
            list.to_str().expect("list path"),
            "--mo2",
            "--apply-activation",
            "--json",
        ],
    );
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse import report");
    assert_eq!(report["activated"], 0);
    assert_eq!(report["deactivated"], 1);
    let profile: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(
            root.join(".sa-mod-manager")
                .join("profiles")
                .join("act.json"),
        )
        .expect("read profile"),
    )
    .expect("parse profile");
    let mut low_enabled = None;
    for entry in profile["mods"].as_array().expect("mods")
    {
        if entry["id"] == "low_mod"
        {
            low_enabled = entry["enabled"].as_bool();
        }
    }
    assert_eq!(low_enabled, Some(false), "the - marker disables the mod");
    fs::remove_dir_all(&root).expect("remove fixture");
}

fn write_declared_mod(
    root: &Path,
    id: &str,
    metadata_id: &str,
    requires: &[&str],
)
{
    let dir = root.join(".sa-mod-manager").join("mods").join(id);
    fs::create_dir_all(&dir).expect("create mod dir");
    let dependencies: Vec<serde_json::Value> = requires
        .iter()
        .map(|dependency| {
            serde_json::json!({
                "id": dependency,
                "kind": "requires",
                "mandatory": true,
            })
        })
        .collect();
    let document = serde_json::json!({
        "version": 1,
        "id": id,
        "package": root.join("packages").join(id).display().to_string(),
        "enabled": true,
        "install_roots": [],
        "package_metadata": [{
            "source": "fabric.mod.json",
            "format": "fabric",
            "id": metadata_id,
            "name": metadata_id,
            "version": "1.0.0",
            "dependencies": dependencies
        }]
    });
    fs::write(
        dir.join("mod.json"),
        serde_json::to_string_pretty(&document).expect("serialize mod"),
    )
    .expect("write mod config");
}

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
    assert_eq!(report["enabled"].as_array().map(|rows| rows.len()), Some(1));
    assert_eq!(report["enabled"][0]["provider"], "library");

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

#[test]
fn profile_key_patches_set_and_remove_keys_end_to_end()
{
    let root = temp_root("key-patch");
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
    let original = b"[health]\nmax=100\narmor=100\n[audio]\nmax=1\n";
    fs::write(&target, original).expect("write target");
    let game = root.display().to_string();

    run(&root, &["init", "--game", &game]);
    run(&root, &["profile-new", "patched", "--game", &game]);
    run(
        &root,
        &[
            "profile-patch",
            "patched",
            "data/settings.ini",
            "--op",
            "set-key",
            "--key",
            "max",
            "--value",
            "777",
            "--section",
            "health",
            "--game",
            &game,
        ],
    );
    run(
        &root,
        &[
            "profile-patch",
            "patched",
            "data/settings.ini",
            "--op",
            "remove-key",
            "--key",
            "armor",
            "--section",
            "health",
            "--game",
            &game,
        ],
    );
    // The preview applies the same patches in memory and never writes.
    let preview = run(
        &root,
        &[
            "profile-patches",
            "patched",
            "--preview",
            "data/settings.ini",
            "--game",
            &game,
        ],
    );
    let preview_text = String::from_utf8_lossy(&preview.stdout);
    assert!(
        preview_text.contains("max=777"),
        "preview shows the new value: {preview_text}"
    );
    assert_eq!(
        fs::read(&target).expect("read preview target"),
        original,
        "the preview does not write"
    );

    // Portable patch files carry the same map to another profile.
    let patch_file = root.join("patches.json");
    run(
        &root,
        &[
            "profile-export-patches",
            "patched",
            "--output",
            patch_file.to_str().expect("patch file path"),
            "--game",
            &game,
        ],
    );
    run(&root, &["profile-new", "imported-patches", "--game", &game]);
    run(
        &root,
        &[
            "profile-import-patches",
            "imported-patches",
            patch_file.to_str().expect("patch file path"),
            "--game",
            &game,
        ],
    );
    let imported = run(
        &root,
        &["profile-patches", "imported-patches", "--game", &game],
    );
    assert!(String::from_utf8_lossy(&imported.stdout).contains("data/settings.ini"));

    run(&root, &["prepare-run", "patched", "--game", &game]);
    let patched = fs::read_to_string(&target).expect("read patched file");
    assert_eq!(patched, "[health]\nmax=777\n[audio]\nmax=1\n");

    let journal = latest_journal(&root);
    run(
        &root,
        &["cleanup-run", &journal.display().to_string(), "--game", &game],
    );
    assert_eq!(
        fs::read(&target).expect("read restored file"),
        original,
        "cleanup restores the pre-run bytes"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn bare_oiv_import_names_openiv_instead_of_unsupported_type()
{
    let root = temp_root("oiv-gate");
    // Import resolves the game adapter before the package type; a GTA V
    // executable makes the fixture a discoverable install.
    fs::write(root.join("GTA5.exe"), b"exe").expect("write exe");
    let package = root.join("RBFX 1.7.oiv");
    fs::write(&package, b"oiv").expect("write package");
    let failed = run_expect_failure(
        &root,
        &[
            "import",
            package.to_str().expect("package path"),
            "--game",
            root.to_str().expect("fixture path"),
        ],
    );
    let message = format!(
        "{}{}",
        String::from_utf8_lossy(&failed.stdout),
        String::from_utf8_lossy(&failed.stderr)
    );
    assert!(
        message.contains("OpenIV"),
        "the refusal names the tool: {message}"
    );
    assert!(!message.contains("unsupported package type"));
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn documentation_only_packages_are_refused_as_empty_imports()
{
    let root = temp_root("empty-import");
    fs::write(root.join("GTA5.exe"), b"exe").expect("write exe");
    let package = root.join("link-only.zip");
    write_zip(
        &package,
        &[(
            "LINK.txt",
            b"Download the real package from https://example.invalid/mod".as_slice(),
        )],
    );
    let failed = run_expect_failure(
        &root,
        &[
            "import",
            package.to_str().expect("package path"),
            "--game",
            root.to_str().expect("fixture path"),
        ],
    );
    let message = format!(
        "{}{}",
        String::from_utf8_lossy(&failed.stdout),
        String::from_utf8_lossy(&failed.stderr)
    );
    assert!(
        message.contains("no installable content"),
        "the refusal explains the package is empty: {message}"
    );
    assert!(!root.join(".sa-mod-manager/mods").exists());
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn standalone_tool_packages_are_refused_with_tool_guidance()
{
    let root = temp_root("tool-package");
    fs::write(root.join("GTAIV.exe"), b"exe").expect("write exe");
    let package = root.join("downgrader.zip");
    write_zip(
        &package,
        &[
            ("IVDowngrader.exe", b"exe".as_slice()),
            ("IVDowngrader.exe.config", b"<config/>".as_slice()),
            ("Data/bin/ClonksCodingLib.dll", b"dll".as_slice()),
        ],
    );
    let failed = run_expect_failure(
        &root,
        &[
            "import",
            package.to_str().expect("package path"),
            "--game",
            root.to_str().expect("fixture path"),
        ],
    );
    let message = format!(
        "{}{}",
        String::from_utf8_lossy(&failed.stdout),
        String::from_utf8_lossy(&failed.stderr)
    );
    assert!(
        message.contains("standalone tool"),
        "the refusal names the tool: {message}"
    );
    assert!(!root.join(".sa-mod-manager/mods").exists());
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn readme_order_instructions_are_recorded_at_import()
{
    let root = temp_root("readme-order");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let package = root.join("ordered.zip");
    write_zip(
        &package,
        &[
            ("OrderedFix.asi", b"asi".as_slice()),
            (
                "Readme.txt",
                b"Load after Proper Fixes.\nLoad before Overlay Base.\n".as_slice(),
            ),
        ],
    );
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    run(
        &root,
        &[
            "import",
            package.to_str().expect("package path"),
            "--game",
            &game,
        ],
    );
    let mods = root.join(".sa-mod-manager").join("mods");
    let config_text = fs::read_dir(&mods)
        .expect("mods dir")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path().join("mod.json"))
        .find(|path| path.is_file())
        .and_then(|path| fs::read_to_string(path).ok())
        .expect("imported config");
    assert!(
        config_text.contains("readme_order"),
        "readme ordering is recorded: {config_text}"
    );
    assert!(config_text.contains("Proper Fixes"));
    assert!(config_text.contains("\"kind\":\"after\""), "{config_text}");
    assert!(config_text.contains("\"kind\":\"before\""), "{config_text}");
    assert!(config_text.contains("Overlay Base"), "{config_text}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn readme_order_edges_apply_in_both_directions()
{
    let root = temp_root("readme-before");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let state = root.join(".sa-mod-manager");
    let mod_a = state.join("mods").join("a").join("mod.json");
    let mod_b = state.join("mods").join("b").join("mod.json");
    fs::create_dir_all(mod_a.parent().expect("mod dir")).expect("create mods");
    fs::create_dir_all(mod_b.parent().expect("mod dir")).expect("create mods");
    fs::write(
        &mod_a,
        r#"{"version":1,"id":"a","package":"x","enabled":true,"install_roots":[]}"#,
    )
    .expect("write mod a");
    for (profile, kind) in [("before", "before"), ("after", "after")]
    {
        fs::write(
            &mod_b,
            format!(
                r#"{{"version":1,"id":"b","package":"x","enabled":true,"install_roots":[],"readme_order":[{{"kind":"{kind}","target":"a","evidence":"Readme.txt line 3: load {kind} a"}}]}}"#
            ),
        )
        .expect("write mod b");
        let document = serde_json::json!({
            "version": 1,
            "name": profile,
            "mods": [
                {"id": "a", "enabled": true, "load_order": 0, "config": mod_a.display().to_string()},
                {"id": "b", "enabled": true, "load_order": 1, "config": mod_b.display().to_string()},
            ]
        });
        let profiles = state.join("profiles");
        fs::create_dir_all(&profiles).expect("create profiles");
        fs::write(
            profiles.join(format!("{profile}.json")),
            serde_json::to_string_pretty(&document).expect("serialize profile"),
        )
        .expect("write profile");

        let output = run(&root, &["load-order", profile, "--game", &game, "--json"]);
        let report: serde_json::Value =
            serde_json::from_slice(&output.stdout).expect("parse load order");
        let ids: Vec<&str> = report["order"]
            .as_array()
            .expect("order list")
            .iter()
            .map(|entry| entry["id"].as_str().expect("order id"))
            .collect();
        let expected: Vec<&str> = if kind == "before" {
            vec!["b", "a"]
        } else {
            vec!["a", "b"]
        };
        assert_eq!(ids, expected, "readme `{kind}` direction: {}", output.stdout.escape_ascii());
        let edge = report["constraints"]
            .as_array()
            .expect("constraints")
            .iter()
            .find(|constraint| constraint["source"] == "readme")
            .expect("readme edge");
        assert_eq!(edge["status"], "applied");
    }
    fs::remove_dir_all(&root).expect("remove fixture");
}

// Real-world shape: `INTER 'QuantV' 2023 ReShade Presets` (D:/GTA 5/Graphics)
// ships Presets/QuantV_basic.ini and QuantV_cinematic.ini differing mainly in
// the top-level Techniques line and per-effect [*.fx] settings.
#[test]
fn preset_inspect_and_mix_work_on_reshade_style_configs()
{
    let root = temp_root("preset-mix");
    let base = root.join("ReShade.ini");
    fs::write(
        &base,
        "; base preset\n[GENERAL]\nEffectSearchPaths=.\nPreprocessorDefinitions=RESHADE_\n",
    )
    .expect("write fixture");
    let overlay = root.join("Preset.ini");
    fs::write(
        &overlay,
        "[GENERAL]\nPreprocessorDefinitions=MY_DEF\n[Effects]\nTechnique=Levels\n",
    )
    .expect("write fixture");
    let output = run(
        &root,
        &[
            "preset",
            "mix",
            base.to_str().expect("path"),
            overlay.to_str().expect("path"),
            "--output",
            "mixed.ini",
            "--only",
            "GENERAL/PreprocessorDefinitions",
            "--save-plan",
            "saved-plan.json",
        ],
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("applied: 1"));
    let mixed = fs::read_to_string(root.join("mixed.ini")).expect("read mixed preset");
    assert!(mixed.contains("PreprocessorDefinitions=MY_DEF"), "{mixed}");
    assert!(!mixed.contains("Technique=Levels"), "only the selection applies");
    assert!(mixed.contains("; base preset"), "layout is preserved");

    // The saved recipe replays the same mix through mix-plan.
    let saved = fs::read_to_string(root.join("saved-plan.json")).expect("read saved plan");
    let plan: serde_json::Value = serde_json::from_str(&saved).expect("parse saved plan");
    assert_eq!(plan["version"], 1);
    assert_eq!(plan["picks"][0]["only"][0], "GENERAL/PreprocessorDefinitions");
    run(
        &root,
        &[
            "preset",
            "mix-plan",
            base.to_str().expect("path"),
            "--plan",
            "saved-plan.json",
            "--output",
            "replayed.ini",
        ],
    );
    let replayed = fs::read_to_string(root.join("replayed.ini")).expect("read replayed preset");
    assert_eq!(replayed, mixed, "a saved plan replays the same mix");

    // A section wildcard takes every setting the overlay has in that section.
    run(
        &root,
        &[
            "preset",
            "mix",
            base.to_str().expect("path"),
            overlay.to_str().expect("path"),
            "--output",
            "section.ini",
            "--only",
            "GENERAL/*",
        ],
    );
    let section = fs::read_to_string(root.join("section.ini")).expect("read section mix");
    assert!(section.contains("PreprocessorDefinitions=MY_DEF"), "{section}");
    assert!(!section.contains("Technique=Levels"), "other sections stay out");

    let listed = run(&root, &["preset", "inspect", "mixed.ini"]);
    let listed = String::from_utf8_lossy(&listed.stdout);
    assert!(
        listed.contains("[GENERAL] PreprocessorDefinitions = MY_DEF"),
        "{listed}"
    );

    // The same mix can be exported as a portable profile patch document and
    // imported into a profile, so a mix needs no materialized file.
    let exported = run(
        &root,
        &[
            "preset",
            "export-patches",
            base.to_str().expect("path"),
            overlay.to_str().expect("path"),
            "--target",
            "ReShade.ini",
            "--output",
            "mix-patches.json",
            "--only",
            "GENERAL/PreprocessorDefinitions",
        ],
    );
    assert!(String::from_utf8_lossy(&exported.stdout).contains("operations: 1"));
    let root_text = root.to_str().expect("path");
    run(&root, &["profile-new", "p", root_text]);
    run(
        &root,
        &[
            "profile-import-patches",
            "p",
            "mix-patches.json",
            "--game",
            root_text,
        ],
    );
    let patches = run(&root, &["profile-patches", "p", "--json", "--game", root_text]);
    let patches = String::from_utf8_lossy(&patches.stdout);
    assert!(patches.contains("ReShade.ini"), "{patches}");
    assert!(patches.contains("PreprocessorDefinitions"), "{patches}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn preset_mix_plan_takes_settings_from_several_presets()
{
    let root = temp_root("preset-mix-plan");
    let base = root.join("Base.ini");
    fs::write(&base, "; base\n[GENERAL]\nSharp=1\nSky=0\nCloud=0\n").expect("write base");
    let cinematic = root.join("Cinematic.ini");
    fs::write(&cinematic, "[GENERAL]\nSharp=5\nSky=2\nCloud=6\n").expect("write overlay");
    let bright = root.join("Bright.ini");
    fs::write(&bright, "[GENERAL]\nSky=9\nCloud=8\n").expect("write overlay");
    let plan = root.join("plan.json");
    fs::write(
        &plan,
        serde_json::to_string_pretty(&serde_json::json!({
            "version": 1,
            "picks": [
                {"from": cinematic.display().to_string(), "only": ["GENERAL/Sharp"]},
                {"from": bright.display().to_string(), "only": ["GENERAL/Sky"]},
            ]
        }))
        .expect("serialize plan"),
    )
    .expect("write plan");
    let output = run(
        &root,
        &[
            "preset",
            "mix-plan",
            base.to_str().expect("base path"),
            "--plan",
            plan.to_str().expect("plan path"),
            "--output",
            "mixed.ini",
            "--json",
        ],
    );
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse mix plan report");
    assert_eq!(report["applied"], 2);
    assert_eq!(report["picks"][0]["applied"], 1);
    assert_eq!(report["picks"][1]["applied"], 1);
    let mixed = fs::read_to_string(root.join("mixed.ini")).expect("read mixed preset");
    assert!(mixed.contains("Sharp=5"), "{mixed}");
    assert!(mixed.contains("Sky=9"), "{mixed}");
    assert!(mixed.contains("Cloud=0"), "unselected settings keep the base value");

    let dry = run(
        &root,
        &[
            "preset",
            "mix-plan",
            base.to_str().expect("base path"),
            "--plan",
            plan.to_str().expect("plan path"),
            "--output",
            "dry.ini",
            "--dry-run",
        ],
    );
    assert!(String::from_utf8_lossy(&dry.stdout).contains("dry run"));
    assert!(!root.join("dry.ini").exists(), "a dry run writes nothing");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn compose_builds_a_package_from_picked_files_with_provenance()
{
    let root = temp_root("compose");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let alpha = root.join("alpha_src");
    let beta = root.join("beta_src");
    for source in [&alpha, &beta]
    {
        fs::create_dir_all(source.join("models").join("txd")).expect("create fixture");
    }
    fs::write(alpha.join("models").join("txd").join("skin.txd"), b"alpha-skin")
        .expect("write fixture");
    fs::write(beta.join("models").join("txd").join("skin.txd"), b"beta-skin")
        .expect("write fixture");
    fs::write(alpha.join("unique.txd"), b"unique").expect("write fixture");
    fs::write(alpha.join("vehicle.dff"), b"model").expect("write fixture");

    let state = root.join(".sa-mod-manager");
    let mut config_paths = Vec::new();
    for (id, source, load_order) in [("alpha", &alpha, 100), ("beta", &beta, 200)]
    {
        let dir = state.join("mods").join(id);
        fs::create_dir_all(&dir).expect("create fixture");
        let config_path = dir.join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"{id}","package":"x","source_root":"{}","install_roots":[{{"source":".","target":".","kind":"direct","enabled":true}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
        config_paths.push((load_order, config_path));
    }
    let profiles = state.join("profiles");
    fs::create_dir_all(&profiles).expect("create fixture");
    fs::write(
        profiles.join("stress.json"),
        format!(
            r#"{{"version":1,"name":"stress","mods":[{{"id":"alpha","enabled":true,"load_order":100,"config":"{}"}},{{"id":"beta","enabled":true,"load_order":200,"config":"{}"}}]}}"#,
            config_paths[0].1.display().to_string().replace('\\', "\\\\"),
            config_paths[1].1.display().to_string().replace('\\', "\\\\")
        ),
    )
    .expect("write fixture");
    let root_text = root.to_str().expect("path");

    let winner_pack = root.join("winner_pack");
    run(
        &root,
        &[
            "compose",
            winner_pack.to_str().expect("path"),
            "--take",
            "models/txd/skin.txd",
            "--save-plan",
            "plan.json",
            "--profile",
            "stress",
            "--game",
            root_text,
        ],
    );
    assert_eq!(
        fs::read(winner_pack.join("models").join("txd").join("skin.txd"))
            .expect("read composed file"),
        b"beta-skin",
        "the profile winner is taken by default"
    );
    assert!(root.join("plan.json").is_file(), "the pick list is saved");

    // A saved plan replays the same selection.
    let replay_pack = root.join("replay_pack");
    run(
        &root,
        &[
            "compose",
            replay_pack.to_str().expect("path"),
            "--plan",
            "plan.json",
            "--profile",
            "stress",
            "--game",
            root_text,
        ],
    );
    assert_eq!(
        fs::read(replay_pack.join("models").join("txd").join("skin.txd"))
            .expect("read replayed file"),
        b"beta-skin",
    );
    let manifest =
        fs::read_to_string(root.join("winner_pack.compose.json")).expect("read manifest");
    assert!(manifest.contains("\"mod_id\": \"beta\""), "{manifest}");
    let readme = fs::read_to_string(winner_pack.join("README.txt")).expect("read provenance");
    assert!(readme.contains("Composition provenance"), "{readme}");
    assert!(readme.contains("models/txd/skin.txd <- beta"), "{readme}");

    let from_pack = root.join("from_pack");
    run(
        &root,
        &[
            "compose",
            from_pack.to_str().expect("path"),
            "--take",
            "models/txd/skin.txd",
            "--from",
            "alpha",
            "--profile",
            "stress",
            "--game",
            root_text,
        ],
    );
    assert_eq!(
        fs::read(from_pack.join("models").join("txd").join("skin.txd"))
            .expect("read composed file"),
        b"alpha-skin",
        "--from takes the named mod's copy"
    );

    // A skip pattern curates the pick: family textures minus one target.
    let skip_pack = root.join("skip_pack");
    run(
        &root,
        &[
            "compose",
            skip_pack.to_str().expect("path"),
            "--take-family",
            "texture",
            "--skip",
            "models/txd/skin.txd",
            "--profile",
            "stress",
            "--game",
            root_text,
        ],
    );
    assert!(
        skip_pack.join("unique.txd").is_file(),
        "unskipped texture is copied"
    );
    assert!(
        !skip_pack.join("models").join("txd").join("skin.txd").exists(),
        "a skipped target is left out of the package"
    );

    let picked = root.join("picked_pack");
    let picked_output = run(
        &root,
        &[
            "compose",
            picked.to_str().expect("path"),
            "--take",
            "models/txd/skin.txd",
            "--import",
            "--profile",
            "stress",
            "--game",
            root_text,
        ],
    );
    assert!(String::from_utf8_lossy(&picked_output.stdout)
        .contains("imported composed package: picked_pack"));
    let listed = run(&root, &["mod", "list", "--json", "--game", root_text]);
    assert!(String::from_utf8_lossy(&listed.stdout).contains("picked_pack"));
    let profile = fs::read_to_string(root.join(".sa-mod-manager").join("profiles").join("stress.json"))
        .expect("read profile");
    assert!(profile.contains("picked_pack"), "{profile}");

    let assets = run(
        &root,
        &[
            "assets",
            "stress",
            "--family",
            "texture",
            "--json",
            "--game",
            root_text,
        ],
    );
    let assets = String::from_utf8_lossy(&assets.stdout);
    assert!(assets.contains("models/txd/skin.txd"), "{assets}");
    assert!(assets.contains("unique.txd"), "{assets}");
    assert!(
        !assets.contains("vehicle.dff"),
        "family filter lists only that family: {assets}"
    );

    let beta_assets = run(
        &root,
        &[
            "assets",
            "stress",
            "--from",
            "beta",
            "--json",
            "--game",
            root_text,
        ],
    );
    let beta_assets = String::from_utf8_lossy(&beta_assets.stdout);
    assert!(
        beta_assets.contains("models/txd/skin.txd"),
        "{beta_assets}"
    );
    assert!(
        !beta_assets.contains("unique.txd"),
        "the mod filter lists only that mod's targets: {beta_assets}"
    );

    let texture_pack = root.join("texture_pack");
    run(
        &root,
        &[
            "compose",
            texture_pack.to_str().expect("path"),
            "--take-family",
            "texture",
            "--profile",
            "stress",
            "--game",
            root_text,
        ],
    );
    assert!(texture_pack
        .join("models")
        .join("txd")
        .join("skin.txd")
        .is_file());
    assert!(texture_pack.join("unique.txd").is_file());
    assert!(
        !texture_pack.join("vehicle.dff").exists(),
        "an asset family pick takes only that family"
    );

    let empty_pack = root.join("empty_pack");
    let output = run(
        &root,
        &[
            "compose",
            empty_pack.to_str().expect("path"),
            "--take",
            "nothing/*.xyz",
            "--profile",
            "stress",
            "--game",
            root_text,
        ],
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("unmatched: nothing/*.xyz"));
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn preset_mix_profile_records_chosen_overlay_values_as_patches()
{
    let root = temp_root("preset-mix-profile");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let alpha = root.join("alpha_src");
    let beta = root.join("beta_src");
    fs::create_dir_all(&alpha).expect("create fixture");
    fs::create_dir_all(&beta).expect("create fixture");
    fs::write(alpha.join("ReShade.ini"), "[GENERAL]\nKey=alpha\nShared=1\n")
        .expect("write fixture");
    fs::write(beta.join("ReShade.ini"), "[GENERAL]\nKey=beta\nShared=1\n")
        .expect("write fixture");
    let state = root.join(".sa-mod-manager");
    let mut config_paths = Vec::new();
    for (id, source, load_order) in [("alpha", &alpha, 100), ("beta", &beta, 200)]
    {
        let dir = state.join("mods").join(id);
        fs::create_dir_all(&dir).expect("create fixture");
        let config_path = dir.join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"{id}","package":"x","source_root":"{}","install_roots":[{{"source":".","target":".","kind":"direct","enabled":true}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
        config_paths.push((load_order, config_path));
    }
    let profiles = state.join("profiles");
    fs::create_dir_all(&profiles).expect("create fixture");
    fs::write(
        profiles.join("p.json"),
        format!(
            r#"{{"version":1,"name":"p","mods":[{{"id":"alpha","enabled":true,"load_order":100,"config":"{}"}},{{"id":"beta","enabled":true,"load_order":200,"config":"{}"}}]}}"#,
            config_paths[0].1.display().to_string().replace('\\', "\\\\"),
            config_paths[1].1.display().to_string().replace('\\', "\\\\")
        ),
    )
    .expect("write fixture");
    let root_text = root.to_str().expect("path");

    let diff = run(
        &root,
        &[
            "preset",
            "diff-profile",
            "--target",
            "ReShade.ini",
            "--profile",
            "p",
            "--game",
            root_text,
        ],
    );
    let diff = String::from_utf8_lossy(&diff.stdout);
    assert!(diff.contains("[GENERAL] Key"), "{diff}");
    assert!(diff.contains("base=beta"), "{diff}");
    assert!(diff.contains("overlay=alpha"), "{diff}");

    // Without --from the nearest losing provider is the overlay, like
    // diff-profile's default.
    let default_loser = run(
        &root,
        &[
            "preset",
            "mix-profile",
            "--target",
            "ReShade.ini",
            "--only",
            "GENERAL/Key",
            "--profile",
            "p",
            "--game",
            root_text,
            "--dry-run",
            "--json",
        ],
    );
    let default_loser: serde_json::Value =
        serde_json::from_slice(&default_loser.stdout).expect("parse default-loser mix");
    assert_eq!(default_loser["overlay_mod"], "alpha");
    assert_eq!(default_loser["operations"], 1);
    assert_eq!(default_loser["applied"], false);

    let output = run(
        &root,
        &[
            "preset",
            "mix-profile",
            "--target",
            "ReShade.ini",
            "--from",
            "alpha",
            "--only",
            "GENERAL/Key",
            "--profile",
            "p",
            "--game",
            root_text,
        ],
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("operations: 1"));
    let patches = run(&root, &["profile-patches", "p", "--json", "--game", root_text]);
    let patches = String::from_utf8_lossy(&patches.stdout);
    assert!(patches.contains("ReShade.ini"), "{patches}");
    assert!(patches.contains("set-key"), "{patches}");
    assert!(patches.contains("alpha"), "{patches}");

    // A dry run reports the same operation without writing a second patch.
    run(
        &root,
        &[
            "preset",
            "mix-profile",
            "--target",
            "ReShade.ini",
            "--from",
            "alpha",
            "--only",
            "GENERAL/Key",
            "--profile",
            "p",
            "--game",
            root_text,
            "--dry-run",
        ],
    );
    let again = run(&root, &["profile-patches", "p", "--json", "--game", root_text]);
    let again = String::from_utf8_lossy(&again.stdout);
    assert_eq!(
        again.matches("set-key").count(),
        1,
        "dry run wrote no extra patch: {again}"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn foreign_diff_compares_installed_files_with_a_plan()
{
    let root = temp_root("foreign-diff");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let source = root.join("alpha_src");
    fs::create_dir_all(source.join("data")).expect("create fixture");
    fs::write(source.join("data").join("a.dat"), b"a").expect("write fixture");
    fs::write(source.join("data").join("b.dat"), b"b").expect("write fixture");
    let state = root.join(".sa-mod-manager");
    let dir = state.join("mods").join("alpha");
    fs::create_dir_all(&dir).expect("create fixture");
    let config_path = dir.join("mod.json");
    fs::write(
        &config_path,
        format!(
            r#"{{"version":1,"id":"alpha","package":"x","source_root":"{}","install_roots":[{{"source":".","target":".","kind":"direct","enabled":true}}]}}"#,
            source.display().to_string().replace('\\', "\\\\")
        ),
    )
    .expect("write fixture");
    let profiles = state.join("profiles");
    fs::create_dir_all(&profiles).expect("create fixture");
    fs::write(
        profiles.join("p.json"),
        format!(
            r#"{{"version":1,"name":"p","mods":[{{"id":"alpha","enabled":true,"load_order":100,"config":"{}"}}]}}"#,
            config_path.display().to_string().replace('\\', "\\\\")
        ),
    )
    .expect("write fixture");
    let installed = root.join("installed.ini");
    fs::write(
        &installed,
        r#"[Some Mod]
ModName=Some Mod
installtype=invalidate
file=data\a.dat
file=data\c.dat
"#,
    )
    .expect("write fixture");

    let root_text = root.to_str().expect("path");
    let output = run(
        &root,
        &[
            "foreign",
            "diff",
            installed.to_str().expect("path"),
            "--profile",
            "p",
            "--game",
            root_text,
        ],
    );
    let output = String::from_utf8_lossy(&output.stdout);
    assert!(output.contains("installed files: 2; plan targets: 2"), "{output}");
    assert!(output.contains("only installed: data/c.dat"), "{output}");
    assert!(output.contains("only plan: data/b.dat"), "{output}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn foreign_apply_enables_the_mods_a_foreign_manager_has_installed()
{
    let root = temp_root("foreign-apply");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let low_source = root.join("sources").join("low");
    let high_source = root.join("sources").join("high");
    make_payload(&low_source, "low.asi");
    make_payload(&high_source, "high.asi");
    write_mod_config(&root, "low_mod", &low_source, "modloader/Low", "modloader");
    write_mod_config(&root, "high_mod", &high_source, "modloader/High", "modloader");
    let state = root.join(".sa-mod-manager");
    let low_config = state.join("mods").join("low_mod").join("mod.json");
    let high_config = state.join("mods").join("high_mod").join("mod.json");
    let profile = serde_json::json!({
        "version": 1,
        "name": "foreign",
        "game_root": root.display().to_string(),
        "mods": [
            {"id": "low_mod", "enabled": false, "load_order": 100, "config": low_config.display().to_string()},
            {"id": "high_mod", "enabled": true, "load_order": 200, "config": high_config.display().to_string()},
        ]
    });
    fs::create_dir_all(state.join("profiles")).expect("create profiles");
    fs::write(
        state.join("profiles").join("foreign.json"),
        serde_json::to_string_pretty(&profile).expect("serialize profile"),
    )
    .expect("write profile");
    let installed = root.join("installed.ini");
    fs::write(
        &installed,
        "[low]\nModName=low_mod\ninstalltype=replace\nfile=modloader/Low/low.asi\n\
         [unknown]\nModName=Unknown Package\nfile=x.file\n",
    )
    .expect("write installed.ini");
    let game = root.to_str().expect("fixture path");

    let preview = run(
        &root,
        &[
            "foreign",
            "apply",
            installed.to_str().expect("installed path"),
            "--profile",
            "foreign",
            "--game",
            game,
            "--json",
        ],
    );
    let preview: serde_json::Value =
        serde_json::from_slice(&preview.stdout).expect("parse preview report");
    assert_eq!(preview["activated"], 1);
    assert_eq!(preview["applied"], false);
    let unmatched: Vec<&str> = preview["unmatched"]
        .as_array()
        .expect("unmatched")
        .iter()
        .filter_map(|name| name.as_str())
        .collect();
    assert!(unmatched.iter().any(|name| name.contains("Unknown Package")));

    run(
        &root,
        &[
            "foreign",
            "apply",
            installed.to_str().expect("installed path"),
            "--profile",
            "foreign",
            "--game",
            game,
            "--apply",
        ],
    );
    let profile: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(state.join("profiles").join("foreign.json")).expect("read profile"),
    )
    .expect("parse profile");
    let mut low_enabled = None;
    for entry in profile["mods"].as_array().expect("mods")
    {
        if entry["id"] == "low_mod"
        {
            low_enabled = entry["enabled"].as_bool();
        }
    }
    assert_eq!(low_enabled, Some(true), "the foreign install enables the mod");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn dev_link_registers_a_working_folder_in_place()
{
    let root = temp_root("dev-link");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let working = root.join("MyDevMod");
    fs::create_dir_all(working.join("data")).expect("create fixture");
    fs::write(working.join("data").join("handling.cfg"), b"data").expect("write fixture");
    let root_text = root.to_str().expect("path");
    run(&root, &["profile-new", "devp", root_text]);

    let output = run(
        &root,
        &[
            "dev-link",
            working.to_str().expect("path"),
            "--profile",
            "devp",
            "--target",
            "modloader/MyDevMod",
            "--game",
            root_text,
        ],
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("linked: mydevmod"));
    let state = root.join(".sa-mod-manager");
    assert!(state.join("mods").join("mydevmod").join("mod.json").is_file());
    assert!(
        !state.join("library").join("mydevmod").exists(),
        "dev links never copy into the library"
    );
    let profile = fs::read_to_string(state.join("profiles").join("devp.json"))
        .expect("read profile");
    assert!(profile.contains("\"mydevmod\""), "{profile}");

    // The run plan reads the live folder, so edits are picked up without a
    // re-import.
    fs::write(working.join("data").join("new.cfg"), b"new").expect("write edit");
    let plan = run(
        &root,
        &["plan-run", "devp", "--json", "--game", root_text],
    );
    let plan = String::from_utf8_lossy(&plan.stdout);
    assert!(plan.contains("modloader/MyDevMod"), "{plan}");
    assert!(
        plan.contains("\"files\": 2"),
        "the plan counts the edited folder's files: {plan}"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn import_batch_imports_good_packages_and_reports_failures()
{
    let root = temp_root("import-batch");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let batch = root.join("packages");
    fs::create_dir_all(&batch).expect("create fixture");
    write_zip(&batch.join("good.zip"), &[("CLEO/thing.cs", b"content")]);
    fs::write(batch.join("bad.rar"), b"not a rar archive").expect("write fixture");
    let root_text = root.to_str().expect("path");
    let output = run_expect_failure(
        &root,
        &[
            "import-batch",
            batch.to_str().expect("path"),
            "--game",
            root_text,
        ],
    );
    let output = String::from_utf8_lossy(&output.stdout);
    assert!(output.contains("failed:"), "{output}");
    assert!(output.contains("imported 1 of 2"), "{output}");
    let listed = run(&root, &["mod", "list", "--json", "--game", root_text]);
    let listed = String::from_utf8_lossy(&listed.stdout);
    assert!(listed.contains("\"good\""), "{listed}");
    fs::remove_dir_all(&root).expect("remove fixture");
}
