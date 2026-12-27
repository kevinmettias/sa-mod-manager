//! Assets two modloader folders both replace: the conflict listing, the files a profile hides, the folder `explain` names and a code-page modloader.ini.

use std::fs;
use super::harness::*;

/// Two ModLoader mods that both replace a model sit in their own sandbox
/// folders, so their copies never share a path: `conflicts` said "no file
/// conflicts" though ModLoader loads only one of them. The ModLoader asset
/// conflict is listed with the winner the run's own priorities pick.
#[test]
fn conflicts_lists_a_model_two_modloader_folders_both_replace()
{
    let root = temp_root("modloader-asset-conflict");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let mut mods = Vec::new();
    for (load_order, id) in ["cara", "carb"].into_iter().enumerate()
    {
        let source = root.join("sources").join(id);
        make_payload(&source, "infernus.dff");
        write_mod_config(&root, id, &source, &format!("modloader/{id}"), "modloader");
        let config = root.join(".sa-mod-manager").join("mods").join(id).join("mod.json");
        mods.push(serde_json::json!({
            "id": id, "enabled": true, "load_order": load_order, "config": config.display().to_string(),
        }));
    }
    let profiles = root.join(".sa-mod-manager").join("profiles");
    fs::create_dir_all(&profiles).expect("create profiles");
    let profile = serde_json::json!({"version": 1, "name": "cars", "mods": mods});
    fs::write(profiles.join("cars.json"), profile.to_string()).expect("write profile");
    let game = root.display().to_string();

    let text = run(&root, &["conflicts", "cars", "--game", &game]);
    let text = String::from_utf8_lossy(&text.stdout);
    assert!(
        text.lines().any(|line| line.trim_start().starts_with("infernus.dff -> winner carb")),
        "the later mod's folder wins the model: {text}"
    );
    let json = run(&root, &["conflicts", "cars", "--json", "--game", &game]);
    let document: serde_json::Value = serde_json::from_slice(&json.stdout).expect("parse conflicts json");
    assert_eq!(document.pointer("/loader_conflicts/0/asset"), Some(&serde_json::json!("infernus.dff")), "{document}");
    assert_eq!(document.get("modloader_conflicts"), document.get("loader_conflicts"), "a script may read the first name");
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// A file the profile hides from ModLoader (`profile-ignore`, written to the
/// profile's `IgnoreFiles` by a run) loads from no mod folder: the game keeps
/// its own copy. `conflicts` still named a mod as its winner. The profile's
/// entries are globs, as ModLoader reads them.
#[test]
fn conflicts_leaves_out_a_model_the_profile_hides_from_modloader()
{
    let root = temp_root("modloader-ignored-conflict");
    write_car_profile(&root, &["infernus.dff", "infernus.txd", "cheetah.dff"], &["infernus.dff", "*.txd"]);
    let game = root.display().to_string();

    let json = run(&root, &["conflicts", "cars", "--json", "--game", &game]);
    let document: serde_json::Value = serde_json::from_slice(&json.stdout).expect("parse conflicts json");
    let assets: Vec<&str> = document
        .pointer("/modloader_conflicts")
        .and_then(serde_json::Value::as_array)
        .expect("modloader conflicts")
        .iter()
        .filter_map(|conflict| conflict["asset"].as_str())
        .collect();
    assert_eq!(assets, vec!["cheetah.dff"], "only the model ModLoader still loads from a mod: {document}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// `explain` listed each ModLoader copy as the winner of its own sandbox path
/// (`modloader/cara/infernus.txd winner=cara`), and never which folder the
/// game loads the asset from, or that the profile hides it from ModLoader.
#[test]
fn explain_names_the_folder_modloader_loads_an_asset_from()
{
    let root = temp_root("explain-modloader-winner");
    write_car_profile(&root, &["infernus.dff", "infernus.txd"], &["infernus.dff"]);
    let game = root.display().to_string();

    let json = run(&root, &["explain", "infernus.txd", "--profile", "cars", "--json", "--game", &game]);
    let document: serde_json::Value = serde_json::from_slice(&json.stdout).expect("parse explain json");
    assert_eq!(document.pointer("/modloader_conflicts/0/asset"), Some(&serde_json::json!("infernus.txd")), "{document}");
    assert_eq!(document.pointer("/modloader_conflicts/0/contenders/0/folder"), Some(&serde_json::json!("carb")), "{document}");
    let text = run(&root, &["explain", "infernus.txd", "--profile", "cars", "--game", &game]);
    let text = String::from_utf8_lossy(&text.stdout);
    assert!(text.contains("ModLoader loads infernus.txd from carb"), "{text}");
    let ignored = run(&root, &["explain", "infernus.dff", "--profile", "cars", "--json", "--game", &game]);
    let document: serde_json::Value = serde_json::from_slice(&ignored.stdout).expect("parse explain json");
    assert_eq!(document.pointer("/modloader_ignored"), Some(&serde_json::json!(["infernus.dff"])), "{document}");
    assert!(document.get("modloader_conflicts").is_none(), "no folder loads it: {document}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// ModLoader writes modloader.ini in the system code page. A Russian install's
/// Cyrillic folder names made the file invalid UTF-8, and every report read it
/// as empty: the files the player's own ModLoader profile ignores were still
/// named as conflicts with a winner.
#[test]
fn conflicts_reads_a_code_page_modloader_ini()
{
    let root = temp_root("modloader-code-page-ini");
    write_car_profile(&root, &["infernus.dff", "infernus.txd"], &[]);
    let folder_loader = root.join("modloader");
    fs::create_dir_all(&folder_loader).expect("create modloader");
    let mut ini: Vec<u8> = b"[Folder.Config]\r\nProfile = Mine\r\n\r\n[Profiles.Mine.IgnoreFiles]\r\ninfernus.dff\r\n\r\n[Profiles.Mine.Priority]\r\n".to_vec();
    // A Cyrillic folder name as CP1251 writes it.
    ini.extend([0xCC, 0xEE, 0xE9, b' ', 0xEC, 0xEE, 0xE4]);
    ini.extend(b" = 80\r\n");
    fs::write(folder_loader.join("modloader.ini"), &ini).expect("write ini");
    let game = root.display().to_string();

    let json = run(&root, &["conflicts", "cars", "--json", "--game", &game]);
    let document: serde_json::Value = serde_json::from_slice(&json.stdout).expect("parse conflicts json");
    let assets: Vec<&str> = document
        .pointer("/modloader_conflicts")
        .and_then(serde_json::Value::as_array)
        .expect("modloader conflicts")
        .iter()
        .filter_map(|conflict| conflict["asset"].as_str())
        .collect();
    assert_eq!(assets, vec!["infernus.txd"], "the player's profile ignores infernus.dff: {document}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// A profile `cars` of two ModLoader mods, `cara` then `carb`, that each ship
/// `files`, with the profile's own `IgnoreFiles` entries.
fn write_car_profile(root: &std::path::Path, files: &[&str], ignore_files: &[&str])
{
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let mut mods = Vec::new();
    for (load_order, id) in ["cara", "carb"].into_iter().enumerate()
    {
        let source = root.join("sources").join(id);
        for name in files
        {
            make_payload(&source, name);
        }
        write_mod_config(root, id, &source, &format!("modloader/{id}"), "modloader");
        let config = root.join(".sa-mod-manager").join("mods").join(id).join("mod.json");
        mods.push(serde_json::json!({
            "id": id, "enabled": true, "load_order": load_order, "config": config.display().to_string(),
        }));
    }
    let profiles = root.join(".sa-mod-manager").join("profiles");
    fs::create_dir_all(&profiles).expect("create profiles");
    let profile = serde_json::json!({
        "version": 1, "name": "cars", "mods": mods, "ignore_files": ignore_files,
    });
    fs::write(profiles.join("cars.json"), profile.to_string()).expect("write profile");
}
