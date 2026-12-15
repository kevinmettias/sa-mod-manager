//! Selecting and clearing package option variants after import, and refusing colliding variants.

use std::fs;
use super::*;

/// An option-only package can have one variant selected and cleared after
/// import: the library source is re-analysed, the root appears and disappears,
/// and the human-owned fields (enabled, review) survive the round trip.
#[test]
fn an_option_can_be_selected_and_cleared_without_reimporting()
{
    let root = temp_root("option-select");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("enbseries-shaped");
    fs::create_dir_all(package.join("AsiVersion")).expect("create option");
    fs::create_dir_all(package.join("WrapperVersion")).expect("create option");
    fs::write(package.join("AsiVersion").join("enbseries.asi"), b"asi").expect("write option");
    fs::write(package.join("WrapperVersion").join("enbseries.dll"), b"dll")
        .expect("write option");
    fs::write(
        package.join("readme.txt"),
        "Copy the contents of the AsiVersion folder or the WrapperVersion folder to your game folder.\n",
    )
    .expect("write readme");
    let package = package.to_str().expect("package path");
    run(&root, &["import", package, "--game", &game]);

    let listed = run(&root, &["mod", "list", "--json", "--game", &game]);
    let listed: serde_json::Value = serde_json::from_slice(&listed.stdout).expect("parse mods");
    let id = listed.pointer("/0/id").and_then(serde_json::Value::as_str).expect("mod id").to_string();
    let config = root
        .join(".sa-mod-manager")
        .join("mods")
        .join(&id)
        .join("mod.json");
    let read_config = || -> serde_json::Value {
        return serde_json::from_str(&fs::read_to_string(&config).expect("read config"))
            .expect("parse config");
    };
    let before = read_config();
    assert_eq!(
        before.pointer("/available_options").and_then(serde_json::Value::as_array).expect("options").len(),
        2
    );
    assert!(before.pointer("/included_options").and_then(serde_json::Value::as_array).expect("options").is_empty());
    assert!(before.pointer("/install_roots").and_then(serde_json::Value::as_array).expect("roots").is_empty());

    run(&root, &["option", &id, "AsiVersion", "on", "--game", &game]);
    let selected = read_config();
    assert_eq!(selected.pointer("/included_options/0"), Some(&serde_json::json!("AsiVersion")));
    let roots = selected.pointer("/install_roots").and_then(serde_json::Value::as_array).expect("roots");
    assert_eq!(roots.len(), 1);
    assert_eq!(selected.pointer("/install_roots/0/source"), Some(&serde_json::json!("AsiVersion")));
    assert_eq!(selected.pointer("/install_roots/0/target"), Some(&serde_json::json!(".")));
    assert_eq!(selected.pointer("/enabled"), Some(&serde_json::json!(true)));
    assert_eq!(selected.pointer("/review"), Some(&serde_json::json!("auto")));
    let info = run(&root, &["mod", "info", &id, "--game", &game]);
    let info = String::from_utf8_lossy(&info.stdout);
    assert!(
        info.contains("selected: AsiVersion"),
        "mod info names the selected option: {info}"
    );

    run(&root, &["option", &id, "AsiVersion", "off", "--game", &game]);
    let cleared = read_config();
    assert!(cleared.pointer("/included_options").and_then(serde_json::Value::as_array).expect("options").is_empty());
    assert!(cleared.pointer("/install_roots").and_then(serde_json::Value::as_array).expect("roots").is_empty());
    assert_eq!(
        cleared.pointer("/enabled"), Some(&serde_json::json!(true)),
        "clearing an option does not disable the package"
    );
    let info = run(&root, &["mod", "info", &id, "--game", &game]);
    let info = String::from_utf8_lossy(&info.stdout);
    assert!(
        info.contains("selected: none"),
        "mod info says when nothing is selected: {info}"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// Two selected variants that write the same destination file cannot both be
/// active. Selecting the second names the first and the shared file instead of
/// silently letting deploy order decide the winner.
#[test]
fn selecting_two_variants_that_write_the_same_file_is_refused()
{
    let root = temp_root("option-collision");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("loadscreens.zip");
    write_zip(
        &package,
        &[
            (
                "Readme.txt",
                b"Extract the folder Loadscreens 2K Definitive or Loadscreens 4K Definitive to your Modloader folder.",
            ),
            (
                "Loadscreens 2K Definitive/models/txd/loadscs.txd",
                b"low",
            ),
            (
                "Loadscreens 4K Definitive/models/txd/loadscs.txd",
                b"high",
            ),
        ],
    );
    run(
        &root,
        &[
            "import",
            package.to_str().expect("path"),
            "--game",
            &game,
            "--include",
            "Loadscreens 2K Definitive",
        ],
    );
    let output = run_failing(
        &root,
        &[
            "option",
            "loadscreens",
            "Loadscreens 4K Definitive",
            "on",
            "--game",
            &game,
        ],
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Loadscreens 2K Definitive"),
        "the refusal names the other selection: {stderr}"
    );
    assert!(
        stderr.contains("loadscs.txd"),
        "the refusal names the shared file: {stderr}"
    );
    let config = fs::read_to_string(
        root.join(".sa-mod-manager")
            .join("mods")
            .join("loadscreens")
            .join("mod.json"),
    )
    .expect("read mod config");
    let config: serde_json::Value = serde_json::from_str(&config).expect("parse mod config");
    assert_eq!(
        config.pointer("/included_options"),
        Some(&serde_json::json!(["Loadscreens 2K Definitive"])),
        "the refused selection is not written"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}
