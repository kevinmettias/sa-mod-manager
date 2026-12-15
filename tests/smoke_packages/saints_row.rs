//! Saints Row 2 and 3 package shapes: manual placement, loose overrides, Mods/ adoption, .vpp review, packfiles and cache trees.

use std::fs;
use super::*;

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
    assert_eq!(info.pointer("/roots").and_then(serde_json::Value::as_array).expect("roots").len(), 0);
    let payloads = info
        .pointer("/manual_payloads")
        .and_then(serde_json::Value::as_array)
        .expect("manual payloads");
    assert_eq!(payloads.len(), 1);
    assert_eq!(info.pointer("/manual_payloads/0/path"), Some(&serde_json::json!("videos")));
    assert_eq!(info.pointer("/manual_payloads/0/tool"), Some(&serde_json::json!("manual placement")));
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
    let roots = info.pointer("/roots").and_then(serde_json::Value::as_array).expect("roots");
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
        info.pointer("/manual_payloads").and_then(serde_json::Value::as_array).expect("payloads").len(),
        0,
        "known loose formats are content, not manual steps"
    );
    let options: Vec<&str> = info
        .pointer("/available_options")
        .and_then(serde_json::Value::as_array)
        .expect("options")
        .iter()
        .filter_map(|option| option.as_str())
        .collect();
    assert!(options.iter().any(|option| option.starts_with("Pubic Hair/")));
    assert!(options.iter().any(|option| option.starts_with("Waxed/")));
    let notes: Vec<&str> = info
        .pointer("/notes")
        .and_then(serde_json::Value::as_array)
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
    for entry in profile.pointer("/mods").and_then(serde_json::Value::as_array).expect("profile mods")
    {
        let config_path = entry["config"].as_str().expect("config path");
        let config: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(config_path).expect("read mod config"))
                .expect("parse mod config");
        for root in config.pointer("/install_roots").and_then(serde_json::Value::as_array).expect("install roots")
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
    let mod_id = document.pointer("/id").and_then(serde_json::Value::as_str).expect("mod id").to_string();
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
    let mod_id = document.pointer("/id").and_then(serde_json::Value::as_str).expect("mod id").to_string();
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
    let mod_id = document.pointer("/id").and_then(serde_json::Value::as_str).expect("mod id").to_string();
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
