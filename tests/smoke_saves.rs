//! Save-routing smoke tests through the real binary: `route = true` formats
//! use the interpreter for `inspect`, `get` and `patch`, unrouted formats keep
//! the package's built-in reader, and an unloaded package's save format is
//! refused instead of falling back to another game's reader.

mod harness;

use harness::*;
use std::fs;
use std::path::PathBuf;

fn repo_packages() -> PathBuf
{
    return PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages");
}

fn repo_fixture(relative: &[&str]) -> PathBuf
{
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for part in relative
    {
        path = path.join(part);
    }
    return path;
}

#[test]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
fn saves_commands_route_bbsave_through_layout_and_keep_gta_sa_on_the_package_reader()
{
    let root = temp_root("save-routing");
    let sample = root.join("sample.bbsave");
    fs::copy(
        repo_fixture(&["packages", "saints-row-2", "fixtures", "sample.bbsave"]),
        &sample,
    )
    .expect("copy the SR2 save fixture");
    let gta_save = root.join("progress_fixture.b");
    fs::copy(
        repo_fixture(&["packages", "gta-sa", "fixtures", "progress_fixture.b"]),
        &gta_save,
    )
    .expect("copy the GTA SA save fixture");
    let packages = repo_packages();
    let packages_arg = packages.display().to_string();
    let config_arg = root.join("manager-config.json").display().to_string();
    let env = [
        ("SA_MOD_MANAGER_PACKAGE_ROOTS", packages_arg.as_str()),
        ("SA_MOD_MANAGER_CONFIG", config_arg.as_str()),
    ];

    let inspected = run_with_env(
        &root,
        &["saves", "inspect", &sample.display().to_string(), "--json"],
        &env,
    );
    let layout: serde_json::Value =
        serde_json::from_slice(&inspected.stdout).expect("parse the SR2 annotated layout");
    assert_eq!(layout["format"], "bbsave");
    assert_eq!(layout["package"]["id"], "saints-row-2");
    assert_eq!(layout["checksum"]["verified"], true);

    let patched = root.join("patched.bbsave");
    run_with_env(
        &root,
        &[
            "saves",
            "patch",
            &sample.display().to_string(),
            "--set",
            "player.cash=61791.00",
            "--output",
            &patched.display().to_string(),
            "--json",
        ],
        &env,
    );
    let got = run_with_env(
        &root,
        &["saves", "get", &patched.display().to_string(), "player.cash"],
        &env,
    );
    assert_eq!(String::from_utf8_lossy(&got.stdout).trim(), "61791.00");

    let gta_inspected = run_with_env(
        &root,
        &["saves", "inspect", &gta_save.display().to_string(), "--json"],
        &env,
    );
    let metadata: serde_json::Value =
        serde_json::from_slice(&gta_inspected.stdout).expect("parse GTA SA metadata");
    assert!(metadata.get("format").is_none(), "GTA SA inspect must not use the layout interpreter: {metadata}");
    assert_eq!(metadata["bytes"], 0x31800);
    assert_eq!(metadata["checksum_ok"], true);
    assert!(metadata.get("save_name").is_some(), "the package reader supplies GTA SA metadata: {metadata}");

    let gta_layout = run_with_env(
        &root,
        &["saves", "layout", &gta_save.display().to_string(), "--json"],
        &env,
    );
    let gta_layout: serde_json::Value =
        serde_json::from_slice(&gta_layout.stdout).expect("parse GTA SA layout");
    assert_eq!(gta_layout["format"], "pc-save");
    assert_eq!(gta_layout["checksum"]["verified"], true);

    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn saves_inspect_refuses_bbsave_when_no_loaded_package_matches_it()
{
    let root = temp_root("save-routing-refusal");
    let sample = root.join("sample.bbsave");
    fs::copy(
        repo_fixture(&["packages", "saints-row-2", "fixtures", "sample.bbsave"]),
        &sample,
    )
    .expect("copy the SR2 save fixture");
    let empty_packages = root.join("empty-packages");
    fs::create_dir_all(&empty_packages).expect("create empty package root");
    let packages_arg = empty_packages.display().to_string();
    let config_arg = root.join("manager-config.json").display().to_string();
    let env = [
        ("SA_MOD_MANAGER_PACKAGE_ROOTS", packages_arg.as_str()),
        ("SA_MOD_MANAGER_CONFIG", config_arg.as_str()),
    ];

    let refused = run_failing_with_env(
        &root,
        &["saves", "inspect", &sample.display().to_string()],
        &env,
    );
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&refused.stdout),
        String::from_utf8_lossy(&refused.stderr)
    );
    assert!(
        text.contains("no loaded package save layout matches"),
        "a .bbsave with no package must be refused: {text}"
    );
    assert!(
        text.contains(&packages_arg),
        "the refusal names the configured package root searched: {text}"
    );
    assert!(
        !text.contains("save: ") && !text.contains("version:"),
        "the .bbsave must never fall through to the GTA SA reader: {text}"
    );

    let unloaded = root.join("unloaded-packages");
    let sr2 = unloaded.join("saints-row-2");
    fs::create_dir_all(&sr2).expect("create unloaded package folder");
    fs::copy(
        repo_fixture(&["packages", "saints-row-2", "save-layout.toml"]),
        sr2.join("save-layout.toml"),
    )
    .expect("copy the SR2 save layout without a package manifest");
    let unloaded_arg = unloaded.display().to_string();
    let env_unloaded = [
        ("SA_MOD_MANAGER_PACKAGE_ROOTS", unloaded_arg.as_str()),
        ("SA_MOD_MANAGER_CONFIG", config_arg.as_str()),
    ];
    let refused = run_failing_with_env(
        &root,
        &["saves", "inspect", &sample.display().to_string()],
        &env_unloaded,
    );
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&refused.stdout),
        String::from_utf8_lossy(&refused.stderr)
    );
    assert!(
        text.contains("saints-row-2"),
        "the refusal names the package that declares the format: {text}"
    );
    assert!(
        text.contains(&unloaded_arg),
        "the refusal names the package root searched: {text}"
    );

    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn saves_restore_takes_a_snapshot_of_a_moved_folder_only_when_told_to()
{
    let root = temp_root("save-restore-moved");
    let game = root.join("game");
    fs::create_dir_all(&game).expect("create the game folder");
    fs::write(game.join("gta_sa.exe"), b"exe").expect("write the executable");
    let [before, after] = ["saves-before", "saves-after"].map(|name| return root.join(name));
    for (folder, body) in [(&before, b"one"), (&after, b"two")]
    {
        fs::create_dir_all(folder).expect("create a save folder");
        fs::write(folder.join("GTASAsf1.b"), body).expect("write a save");
    }
    let packages = repo_packages().display().to_string();
    let config = root.join("manager-config.json").display().to_string();
    let env = [
        ("SA_MOD_MANAGER_PACKAGE_ROOTS", packages.as_str()),
        ("SA_MOD_MANAGER_CONFIG", config.as_str()),
    ];
    let game = game.display().to_string();
    let backups = root.join("backups").display().to_string();
    let [before_arg, after_arg] = [&before, &after].map(|folder| return folder.display().to_string());
    let folders = ["--game", game.as_str(), "--save-backup-dir", backups.as_str(), "--save-root"];

    let taken = run_with_env(&root, &[&["saves", "snapshot"], &folders[..], &[before_arg.as_str()]].concat(), &env);
    let taken = String::from_utf8_lossy(&taken.stdout).to_string();
    let snapshot = taken
        .lines()
        .find_map(|line| return line.strip_prefix("snapshot: "))
        .expect("the snapshot is named")
        .trim();
    let restore = [
        &["saves", "restore", snapshot, "--yes", "--force", "--save-backup", "off"],
        &folders[..],
        &[after_arg.as_str()],
    ]
    .concat();

    let refused = run_failing_with_env(&root, &restore, &env);
    let refused = String::from_utf8_lossy(&refused.stderr).to_string();
    for named in [before_arg.as_str(), after_arg.as_str(), "--from-other-folder"]
    {
        assert!(refused.contains(named), "{named} is named: {refused}");
    }
    assert_eq!(fs::read(after.join("GTASAsf1.b")).expect("read the live save"), b"two");

    let restored = run_with_env(&root, &[&restore[..], &["--from-other-folder"]].concat(), &env);
    let restored = String::from_utf8_lossy(&restored.stdout).to_string();
    assert_eq!(fs::read(after.join("GTASAsf1.b")).expect("read the restored save"), b"one");
    // Save backups are off, and the saves it replaced are copied all the same.
    let copy = restored
        .lines()
        .find_map(|line| return line.strip_prefix("pre-restore copy : "))
        .expect("the copy taken first is named")
        .trim();
    let copied = root.join("backups").join(copy).join("GTASAsf1.b");
    assert_eq!(fs::read(copied).expect("read the copy"), b"two");
    fs::remove_dir_all(&root).expect("remove the fixture");
}
