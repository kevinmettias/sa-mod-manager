//! Steam launch-option editing: only the real `UserLocalConfigStore` app block
//! is touched, the previous localconfig is backed up, and remove restores the
//! original bytes.

mod harness;

use std::fs;

use harness::{run, temp_root};

fn fixture_localconfig() -> String
{
    return "\"UserLocalConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"apps\"\n\t\t\t\t{\n\t\t\t\t\t\"12120\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"Playtime\"\t\t\"1\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n\t\"apps\"\n\t{\n\t\t\"12120\"\n\t\t{\n\t\t\t\"LaunchOptions\"\t\t\"decoy\"\n\t\t}\n\t}\n}\n".to_string();
}

#[test]
fn install_status_and_remove_round_trip_a_fixture_localconfig()
{
    let root = temp_root("steam-intercept");
    let library = root.join("SteamLibrary");
    let game = library.join("steamapps").join("common").join("GTA SA");
    fs::create_dir_all(&game).expect("create game dir");
    fs::write(game.join("gta_sa.exe"), b"exe").expect("write exe");
    fs::write(
        library.join("steamapps").join("appmanifest_12120.acf"),
        "\"AppState\"\n{\n\t\"appid\"\t\t\"12120\"\n\t\"installdir\"\t\t\"GTA SA\"\n}\n",
    )
    .expect("write appmanifest");
    let localconfig = root.join("localconfig.vdf");
    let original = fixture_localconfig();
    fs::write(&localconfig, &original).expect("write localconfig");
    let shim = root.join("sa-mod-manager-shim.exe");
    fs::write(&shim, b"shim").expect("write shim");

    let game_text = game.display().to_string();
    let localconfig_text = localconfig.display().to_string();
    let shim_text = shim.display().to_string();
    let output = run(
        &root,
        &[
            "steam",
            "intercept",
            "install",
            "--game",
            &game_text,
            "--localconfig",
            &localconfig_text,
            "--shim",
            &shim_text,
            "--yes",
            "--json",
        ],
    );
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse install report");
    assert_eq!(
        report.get("targets").and_then(serde_json::Value::as_array).expect("targets").len(),
        1
    );
    assert_eq!(report.get("changed"), Some(&serde_json::json!(1)));

    let installed = fs::read_to_string(&localconfig).expect("read installed config");
    assert!(installed.contains("sa-mod-manager-shim.exe"), "{installed}");
    assert!(installed.contains("\"decoy\""), "the decoy apps block is untouched");
    assert!(
        installed.contains("\"LaunchOptions\"") && installed.contains("-- %command%"),
        "{installed}"
    );

    let status = run(
        &root,
        &[
            "steam",
            "intercept",
            "status",
            "--game",
            &game_text,
            "--localconfig",
            &localconfig_text,
            "--shim",
            &shim_text,
            "--json",
        ],
    );
    let report: serde_json::Value =
        serde_json::from_slice(&status.stdout).expect("parse status report");
    let current = report
        .pointer("/targets/0/current")
        .and_then(serde_json::Value::as_str)
        .expect("current option");
    assert!(current.contains("sa-mod-manager-shim.exe"), "{current}");

    run(
        &root,
        &[
            "steam",
            "intercept",
            "remove",
            "--game",
            &game_text,
            "--localconfig",
            &localconfig_text,
            "--shim",
            &shim_text,
            "--yes",
            "--json",
        ],
    );
    assert_eq!(
        fs::read_to_string(&localconfig).expect("read restored config"),
        original
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[cfg(windows)]
#[test]
fn shim_dry_run_plans_the_steam_command()
{
    let root = temp_root("steam-shim");
    let game = root.join("GTA SA");
    fs::create_dir_all(&game).expect("create game dir");
    let exe = game.join("gta-sa.exe");
    fs::write(&exe, b"exe").expect("write exe");
    fs::create_dir_all(game.join(".sa-mod-manager")).expect("create state");
    fs::write(game.join(".sa-mod-manager").join("active-profile"), "save-july-2026\n")
        .expect("write active profile");
    let shim = env!("CARGO_BIN_EXE_sa-mod-manager-shim");
    let output = std::process::Command::new(shim)
        .args([
            "--game",
            game.to_str().expect("game path"),
            "--manager",
            harness::binary(),
            "--name",
            "GTA San Andreas",
            "--choice",
            "last",
            "--dry-run",
            "--",
            exe.to_str().expect("exe path"),
            "-windowed",
        ])
        .output()
        .expect("run shim");
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("choice: last"), "{text}");
    assert!(text.contains("gta-sa.exe"), "{text}");
    assert!(text.contains("-windowed"), "{text}");
    assert!(text.contains("profile: save-july-2026"), "{text}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// The game is a small program of Windows that ends by itself.
#[cfg(windows)]
#[test]
fn a_launch_without_mods_backs_the_saves_up_when_there_are_new_ones()
{
    let root = temp_root("steam-shim-backup");
    let (game, saves, logs) = (root.join("game"), root.join("saves"), root.join("logs"));
    let state = game.join(".sa-mod-manager");
    for folder in [&saves, &logs, &state.join("profiles")]
    {
        fs::create_dir_all(folder).expect("create a folder");
    }
    let exe = game.join("SR2_pc.exe");
    let system = std::env::var_os("SystemRoot").expect("Windows has a folder");
    fs::copy(std::path::Path::new(&system).join("System32").join("hostname.exe"), &exe).expect("copy a program");
    let save = saves.join("_1080805429091221013502121726164822.bbsave");
    fs::write(&save, b"first").expect("write the save");
    let profile = serde_json::json!({
        "version": 1, "name": "played", "game_root": game.display().to_string(), "mods": [],
        "save_policy": { "save_root": saves.display().to_string() },
    });
    fs::write(state.join("profiles").join("played.json"), profile.to_string()).expect("write the profile");
    fs::write(state.join("active-profile"), "played").expect("choose the profile");
    let packages = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("packages");
    let started = |program: &str, arguments: &[&str]| {
        let mut child = std::process::Command::new(program)
            .args(arguments)
            .env("SA_MOD_MANAGER_PACKAGE_ROOTS", &packages)
            .env("SA_MOD_MANAGER_CONFIG", root.join("config.json"))
            .env("SA_MOD_MANAGER_LOG_DIR", &logs)
            .stdout(std::process::Stdio::null())
            .spawn()
            .expect("start the program");
        let until = std::time::Instant::now().checked_add(std::time::Duration::from_secs(60)).expect("a time");
        while std::time::Instant::now() < until
        {
            if let Some(status) = child.try_wait().expect("look at the program")
            {
                return status.success();
            }
            std::thread::sleep(std::time::Duration::from_millis(50)); // flakiness: allow: it waits for a program to end, for a minute at most
        }
        child.kill().expect("end the program");
        return false;
    };
    let (game_path, exe_path) = (game.display().to_string(), exe.display().to_string());
    // The shim opens a window when the check refuses, so that is asked first.
    assert!(started(harness::binary(), &["launch-check", "--game", &game_path, "--executable", &exe_path, "--"]));
    let backups = || return fs::read_dir(state.join("save-backups")).map_or(0, Iterator::count);
    let play = || {
        let shim = env!("CARGO_BIN_EXE_sa-mod-manager-shim");
        let arguments =
            ["--game", &game_path, "--manager", harness::binary(), "--name", "Game", "--choice", "no-mods", "--", &exe_path];
        assert!(started(shim, &arguments), "{}", fs::read_to_string(logs.join("shim.log")).unwrap_or_default());
    };
    play();
    assert_eq!(backups(), 1, "{}", fs::read_to_string(logs.join("shim.log")).unwrap_or_default());
    play();
    assert_eq!(backups(), 1, "nothing was saved since");
    fs::write(&save, b"second").expect("the game saves");
    play();
    assert_eq!(backups(), 2);
    let told = fs::read_to_string(logs.join("shim.log")).expect("read the log");
    assert_eq!(told.matches("backup of the saves before the game: ").count(), 3, "{told}");
    fs::remove_file(&save).expect("take the save away");
    play();
    assert_eq!(backups(), 2);
    let told = fs::read_to_string(logs.join("shim.log")).expect("read the log");
    assert!(told.contains("before the game: none"), "it does not claim a backup: {told}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn launch_active_dispatches_on_the_profile_deployment_mode()
{
    let root = temp_root("launch-active");
    let state = root.join(".sa-mod-manager");
    let profiles = state.join("profiles");
    fs::create_dir_all(&profiles).expect("create profiles");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write game executable");
    fs::write(state.join("active-profile"), "native\n").expect("write active profile");
    fs::write(
        profiles.join("native.json"),
        serde_json::to_string_pretty(&serde_json::json!({
            "version": 1,
            "name": "native",
            "game_root": root.display().to_string(),
            "mods": [],
            "deployment": "native"
        }))
        .expect("serialize profile"),
    )
    .expect("write profile");
    let output = run(
        &root,
        &[
            "launch-active",
            "--game",
            root.to_str().expect("root path"),
            "--dry-run",
            "--json",
        ],
    );
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse launch plan");
    assert_eq!(report.get("mode"), Some(&serde_json::json!("native")));
    assert_eq!(report.pointer("/arguments/0"), Some(&serde_json::json!("prepare-run")));
    assert!(report
        .get("arguments")
        .and_then(serde_json::Value::as_array)
        .expect("arguments")
        .contains(&serde_json::json!("--launch")));

    let mut profile: serde_json::Value =
        serde_json::from_slice(&fs::read(profiles.join("native.json")).expect("read profile"))
            .expect("parse profile");
    profile
        .as_object_mut()
        .expect("profile object")
        .insert("deployment".to_string(), serde_json::json!("environment"));
    fs::write(
        profiles.join("native.json"),
        serde_json::to_string_pretty(&profile).expect("serialize profile"),
    )
    .expect("rewrite profile");
    let output = run(
        &root,
        &[
            "launch-active",
            "--game",
            root.to_str().expect("root path"),
            "--dry-run",
            "--json",
        ],
    );
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse environment plan");
    assert_eq!(report.get("mode"), Some(&serde_json::json!("environment")));
    assert_eq!(report.pointer("/arguments/0"), Some(&serde_json::json!("environment")));
    assert_eq!(report.pointer("/arguments/1"), Some(&serde_json::json!("launch")));
    fs::remove_dir_all(&root).expect("remove fixture");
}
