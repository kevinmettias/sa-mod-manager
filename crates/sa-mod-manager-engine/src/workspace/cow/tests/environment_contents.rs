//! Tests of what an environment holds: which base folders are left out, patched files, case-folded overlays, disabled, adopted and code-page `ModLoader` content.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn a_base_modloader_folder_in_another_case_is_still_left_out()
{
    // An environment leaves out the base install's ModLoader mod folders,
    // supplying only the profile's. The check matched `modloader` exactly,
    // so an install whose folder is `ModLoader` leaked every base mod
    // folder into the environment, where ModLoader loaded them.
    let root = fixture();
    fs::rename(root.join("modloader"), root.join("modloader-renaming")).fixture("rename");
    fs::rename(root.join("modloader-renaming"), root.join("ModLoader")).fixture("rename");
    fs::create_dir_all(root.join("ModLoader").join("stray")).fixture("create base mod");
    fs::write(root.join("ModLoader").join("stray").join("a.dff"), b"a").fixture("write base mod");

    build_environment(&root, "p").fixture("build");

    let environment = environment_root(&root, "p");
    assert!(
        !environment.join("ModLoader").join("stray").join("a.dff").exists(),
        "the base mod folder is left out"
    );
    assert!(
        environment.join("ModLoader").join("modloader.ini").is_file(),
        "the ini directly under it is kept"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn an_environment_carries_the_profiles_line_patches()
{
    // A run applies the profile's line patches after every mod copy. The
    // environment build never did, so playing through the environment
    // ran the unpatched files.
    let root = fixture();
    let path = state_directory(&root).join("profiles").join("p.json");
    let mut profile = read_profile_json(&path).fixture("read profile");
    profile.extra.insert(
        "patches".to_string(),
        serde_json::json!({
            "data/base.dat": [{"op": "replace-line", "match": "base", "line": "patched"}],
            "data/mod.dat": [{"op": "replace-line", "match": "modded", "line": "patched mod"}],
        }),
    );
    write_profile_json(&root, &profile).fixture("write profile");

    build_environment(&root, "p").fixture("build");

    let environment = environment_root(&root, "p");
    assert_eq!(
        fs::read_to_string(environment.join("data").join("base.dat")).fixture("read base"),
        "patched",
        "a patched base file"
    );
    assert_eq!(
        fs::read_to_string(environment.join("data").join("mod.dat")).fixture("read mod"),
        "patched mod",
        "a patched mod file"
    );
    assert_eq!(
        fs::read_to_string(root.join("data").join("base.dat")).fixture("read game base"),
        "base",
        "the game's own file is untouched"
    );
    assert!(verify_environment_fast(&root, "p").fixture("verify").ok, "the patched files verify");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn an_overlay_replaces_a_base_file_spelled_in_another_case()
{
    // The game ships data/Mod.dat; the mod places data/mod.dat. On a
    // case-insensitive file system that is one file, and the overlay
    // replaced it, but the manifest kept the base entry beside the
    // overlay, so every verify reported the file as changed.
    let root = fixture();
    fs::write(root.join("data").join("Mod.dat"), b"vanilla").fixture("write base");

    build_environment(&root, "p").fixture("build");
    let report = verify_environment(&root, "p").fixture("verify");

    assert!(report.changed.is_empty(), "changed: {:?}", report.changed);
    assert!(report.unexpected.is_empty(), "unexpected: {:?}", report.unexpected);
    assert!(report.ok, "{report:?}");
    let manifest = read_manifest(&root, "p").fixture("read").fixture("manifest");
    assert!(
        manifest
            .base
            .iter()
            .all(|entry| !entry.path.eq_ignore_ascii_case("data/mod.dat")),
        "the overlay owns the path"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_mod_disabled_in_its_own_config_stays_out_of_the_environment()
{
    // A run deploys nothing from a mod whose mod.json says enabled:false.
    // The run plan an environment is built from checked only the review
    // gate, so the environment received that mod's files anyway.
    let root = fixture();
    let config_path = state_directory(&root).join("mods").join("m").join("mod.json");
    let mut config: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&config_path).fixture("read config"))
            .fixture("parse config");
    config
        .as_object_mut()
        .fixture("config object")
        .insert("enabled".to_string(), serde_json::Value::Bool(false));
    fs::write(&config_path, config.to_string()).fixture("write config");

    build_environment(&root, "p").fixture("build");

    let environment = environment_root(&root, "p");
    assert!(!environment.join("data").join("mod.dat").exists());
    assert!(!environment.join("data").join("new.dat").exists());
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn an_adopted_modloader_folder_is_part_of_the_environment()
{
    // An adopted mod is deployed in place: its files under modloader/
    // are its source, so the run plan does not copy them. The base walk
    // left out every modloader/<folder> the profile did not place, so the
    // environment launched without the adopted mod and still verified.
    let root = fixture();
    fs::create_dir_all(root.join("modloader").join("Adopted")).fixture("create live mod");
    fs::write(root.join("modloader").join("Adopted").join("x.dff"), b"adopted")
        .fixture("write live mod");
    crate::workspace::adopt::apply_adopt(&root, "p", Activation::LeaveInactive, ProfileMerge::Merge).fixture("adopt");

    build_environment(&root, "p").fixture("build");

    assert_eq!(
        fs::read(environment_root(&root, "p").join("modloader").join("Adopted").join("x.dff"))
            .fixture("the adopted mod is in the environment"),
        b"adopted"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn an_environment_renders_a_code_page_modloader_ini_in_its_own_encoding()
{
    // ModLoader writes modloader.ini in the system code page. An
    // environment's copy was read only as UTF-8, so a Russian install's
    // Cyrillic folder names failed the environment's ModLoader render.
    let root = fixture();
    let environment = root.join("environment-under-test");
    let ini = environment.join("modloader").join("modloader.ini");
    fs::create_dir_all(ini.parent().fixture("parent")).fixture("create fixture");
    // literal: allow: the fixture bytes are a Cyrillic folder name as CP1251 writes it
    let cyrillic_name: &[u8] = &[0xCC, 0xEE, 0xE9, b' ', 0xEC, 0xEE, 0xE4];
    let mut bytes: Vec<u8> = b"[Folder.Config]\r\nProfile = Default\r\n\r\n[Profiles.Default.Priority]\r\n".to_vec();
    bytes.extend(cyrillic_name);
    bytes.extend(b" = 80\r\n");
    fs::write(&ini, &bytes).fixture("write fixture");

    let build = EnvironmentBuild {
        root: &environment,
        game_root: &root,
        profile_name: "p",
    };
    let entry = activate_environment_folder_loader(&build, &[]).fixture("render the environment's profile");

    assert!(entry.is_some(), "the environment's ModLoader profile is rendered");
    let written = fs::read(&ini).fixture("read the rendered ini");
    assert!(
        written.windows(cyrillic_name.len()).any(|window| window == cyrillic_name),
        "the folder name keeps its CP1251 bytes"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}
