//! Package container formats: AES-encrypted archives, Fluffy Manager modinfo metadata and a manager-exported .wrap imported back.

use std::fs;
use std::path::PathBuf;
use super::*;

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
    assert_eq!(info.pointer("/shape"), Some(&serde_json::json!("wrapper-folder")));
    let metadata = info
        .pointer("/package_metadata")
        .and_then(serde_json::Value::as_array)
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

#[test]
fn a_wrap_exported_by_the_manager_imports_back_with_its_root_kinds()
{
    // The exporter writes TargetKind's spelling (`direct-managed`); the wrap
    // reader used to reject it, so a manager-made wrap could not be re-imported.
    let source_root = temp_root("wrap-export");
    fs::write(source_root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = source_root.display().to_string();
    run(&source_root, &["init", "--game", &game]);
    let source = source_root.join("sources").join("wrapped");
    fs::create_dir_all(source.join("payload")).expect("create source");
    fs::write(source.join("payload").join("loader.dll"), b"dll").expect("write payload");
    fs::write(source.join("payload").join("hook.net.dll"), b"dll").expect("write payload");
    let state = source_root.join(".sa-mod-manager");
    fs::create_dir_all(state.join("mods").join("wrapped")).expect("create mod dir");
    let config_path = state.join("mods").join("wrapped").join("mod.json");
    fs::write(
        &config_path,
        format!(
            r#"{{"version":1,"id":"wrapped","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"payload/loader.dll","target":".","kind":"direct-managed","enabled":true,"optional":false}},{{"source":"payload/hook.net.dll","target":"scripts","kind":"scripts","enabled":true,"optional":false}}]}}"#,
            source.display().to_string().replace('\\', "\\\\")
        ),
    )
    .expect("write config");
    let package = source_root.join("wrapped.wrap");
    run(
        &source_root,
        &[
            "wrap",
            "export",
            "wrapped",
            "--output",
            package.to_str().expect("path"),
            "--game",
            &game,
        ],
    );

    let import_root = temp_root("wrap-import");
    fs::write(import_root.join("gta_sa.exe"), b"exe").expect("write exe");
    let import_game = import_root.display().to_string();
    run(&import_root, &["init", "--game", &import_game]);
    run(
        &import_root,
        &[
            "import",
            package.to_str().expect("path"),
            "--game",
            &import_game,
        ],
    );
    let info = run(
        &import_root,
        &["mod", "info", "wrapped", "--game", &import_game, "--json"],
    );
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    let kinds: Vec<&str> = info
        .pointer("/roots")
        .and_then(serde_json::Value::as_array)
        .expect("roots")
        .iter()
        .filter_map(|root| root["kind"].as_str())
        .collect();
    assert_eq!(kinds, vec!["direct-managed", "scripts"], "{kinds:?}");
    let manual = info
        .pointer("/manual_payloads")
        .and_then(serde_json::Value::as_array)
        .expect("manual payloads");
    assert!(
        !manual.iter().any(|payload| payload["path"] == "wrap.json"),
        "the wrapper manifest is metadata, not a manual step: {manual:?}"
    );
    let imported_source = import_root
        .join(".sa-mod-manager")
        .join("library")
        .join("wrapped")
        .join("source");
    assert!(
        !imported_source.join("wrap.json").is_file(),
        "the manifest is not extracted into the mod source"
    );

    // A wrap of the re-imported mod exports again (the manifest is written
    // fresh rather than colliding with a stale copy).
    let again = import_root.join("again.wrap");
    run(
        &import_root,
        &[
            "wrap",
            "export",
            "wrapped",
            "--output",
            again.to_str().expect("path"),
            "--game",
            &import_game,
        ],
    );
    assert!(again.is_file());

    fs::remove_dir_all(&source_root).expect("remove fixture");
    fs::remove_dir_all(&import_root).expect("remove fixture");
}
