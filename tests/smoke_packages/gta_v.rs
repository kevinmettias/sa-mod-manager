//! GTA V package shapes: .oiv installer steps, root ASI plugins and LML overlays.

use std::fs;
use super::*;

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
    assert_eq!(info.pointer("/shape"), Some(&serde_json::json!("mixed")));
    assert_eq!(info.pointer("/roots").and_then(serde_json::Value::as_array).expect("roots").len(), 0);
    let payloads = info
        .pointer("/manual_payloads")
        .and_then(serde_json::Value::as_array)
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
    assert_eq!(
        payloads.len(),
        2,
        "only the cumulative base installer parts apply before an option is chosen"
    );
    assert_eq!(payload("PART ONE.oiv")["tool"], "OpenIV");
    assert_eq!(payload("PART TWO.oiv")["tool"], "OpenIV");
    assert!(
        payload("PART ONE.oiv").get("choice_group").is_none(),
        "installer parts are cumulative, not a choice"
    );
    let options: Vec<&str> = info
        .pointer("/available_options")
        .and_then(serde_json::Value::as_array)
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
    run(
        &root,
        &["option", "nve", "Optional Add-Ons", "on", "--game", &game],
    );
    let info = run(&root, &["mod", "info", "nve", "--game", &game, "--json"]);
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    let payloads = info.pointer("/manual_payloads").and_then(serde_json::Value::as_array).expect("manual payloads");
    assert_eq!(
        payloads.len(),
        4,
        "the optional group adds its payload but not the unchosen density alternatives"
    );
    assert!(payloads.iter().any(|payload| payload["path"]
        .as_str()
        .is_some_and(|path| path.ends_with("UNINSTALL - Darker Nights.oiv"))));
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
    let mod_id = document.pointer("/id").and_then(serde_json::Value::as_str).expect("mod id").to_string();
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
