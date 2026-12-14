//! Package-shape smoke tests: imports, adoption and external-tool steps across
//! the supported adapters, run through the real binary against temp folders.

mod harness;

use std::fs;
use std::path::PathBuf;

use harness::*;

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
    run(
        &root,
        &["option", "nve", "Optional Add-Ons", "on", "--game", &game],
    );
    let info = run(&root, &["mod", "info", "nve", "--game", &game, "--json"]);
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    let payloads = info["manual_payloads"].as_array().expect("manual payloads");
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

#[test]
fn loot_order_import_applies_rules_and_reports_a_missing_target()
{
    let root = temp_root("loot-import");
    write_two_mod_profile(&root, "loot", "extension_mod", "base_mod");
    let userlist = root.join("userlist.yaml");
    fs::write(
        &userlist,
        "plugins:\n  - name: 'extension_mod'\n    after: ['base_mod']\n    req: ['absent_mod']\ngroups:\n  - name: 'ui'\n    after: ['base']\n",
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
    assert!(statuses.contains(&"missing-requirement"));
    assert!(
        report["unmatched_groups"]
            .as_array()
            .expect("unmatched groups")
            .iter()
            .any(|group| group == "ui"),
        "a group defined only in a masterlist is named: {}",
        report["unmatched_groups"]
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
fn preflight_warns_when_a_readme_conflict_names_an_enabled_mod()
{
    let root = temp_root("readme-conflict");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let state = root.join(".sa-mod-manager");
    let alpha_config = state.join("mods").join("alpha").join("mod.json");
    let beta_config = state.join("mods").join("beta").join("mod.json");
    fs::create_dir_all(alpha_config.parent().expect("config dir")).expect("create mods");
    fs::create_dir_all(beta_config.parent().expect("config dir")).expect("create mods");
    fs::write(
        &alpha_config,
        serde_json::json!({
            "version": 1,
            "id": "alpha",
            "name": "Alpha Visuals",
            "package": "x",
            "enabled": true,
            "install_roots": [],
            "readme_conflicts": [{
                "text": "These mods are NOT compatible with Alpha: -Beta Blocker Mod",
                "evidence": "Incompatible Mods.txt line 2",
            }],
        })
        .to_string(),
    )
    .expect("write alpha");
    fs::write(
        &beta_config,
        serde_json::json!({
            "version": 1,
            "id": "beta",
            "name": "Beta Blocker Mod",
            "package": "y",
            "enabled": true,
            "install_roots": [],
        })
        .to_string(),
    )
    .expect("write beta");
    let profile = serde_json::json!({
        "version": 1,
        "name": "rc",
        "mods": [
            {"id": "alpha", "enabled": true, "load_order": 0, "config": alpha_config.display().to_string()},
            {"id": "beta", "enabled": true, "load_order": 1, "config": beta_config.display().to_string()},
        ]
    });
    let profiles = state.join("profiles");
    fs::create_dir_all(&profiles).expect("create profiles");
    fs::write(
        profiles.join("rc.json"),
        serde_json::to_string_pretty(&profile).expect("serialize profile"),
    )
    .expect("write profile");

    let output = run(&root, &["preflight", "rc", "--game", &game, "--json", "--force"]);
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse preflight");
    let warnings: Vec<&str> = report["warnings"]
        .as_array()
        .expect("warnings")
        .iter()
        .filter_map(|warning| warning.as_str())
        .collect();
    assert!(
        warnings
            .iter()
            .any(|warning| warning.contains("readme lists") && warning.contains("beta")),
        "{warnings:?}"
    );

    // The same declarations are inspectable on the mod itself.
    let info = run(&root, &["mod", "info", "alpha", "--json", "--game", &game]);
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    assert_eq!(
        info["readme_conflicts"][0]["text"],
        "These mods are NOT compatible with Alpha: -Beta Blocker Mod"
    );
    assert!(info["readme_conflicts"][0]["evidence"]
        .as_str()
        .expect("evidence")
        .contains("Incompatible Mods.txt"));
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// The Mod Loader distribution is the loader's own runtime: its `modloader`
/// tree installs into the game's loader folder as a bootstrap layer. A mod
/// pack that bundles the loader beside its own `modloader/<mod>` content still
/// sandboxes that content, because only a pure runtime tree is global.
#[test]
fn a_loader_distribution_is_runtime_but_a_bundle_stays_mod_content()
{
    let root = temp_root("loader-distribution");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let loader = root.join("loader.zip");
    write_zip(
        &loader,
        &[
            ("modloader.asi", b"loader"),
            ("modloader/.data/plugins/gta3/std.data.dll", b"plugin"),
            (
                "Readme.txt",
                b"Extract *modloader.asi* and *modloader* folder into your game directory.",
            ),
        ],
    );
    run(&root, &["import", &loader.display().to_string(), "--game", &game]);
    let info = run(&root, &["mod", "info", "loader", "--game", &game, "--json"]);
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse loader");
    let tree = info["roots"]
        .as_array()
        .expect("roots")
        .iter()
        .find(|listed| listed["source"] == "modloader")
        .expect("loader tree root");
    assert_eq!(tree["kind"], "bootstrap");
    assert_eq!(tree["target"], "modloader");

    let bundle = root.join("bundle.zip");
    write_zip(
        &bundle,
        &[
            ("modloader.asi", b"loader"),
            ("modloader/.data/plugins/gta3/std.data.dll", b"plugin"),
            ("modloader/_ESSENTIALS/SilentPatch/SilentPatch.asi", b"asi"),
        ],
    );
    run(&root, &["import", &bundle.display().to_string(), "--game", &game]);
    let info = run(&root, &["mod", "info", "bundle", "--game", &game, "--json"]);
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse bundle");
    let roots = info["roots"].as_array().expect("roots");
    let tree = roots
        .iter()
        .find(|listed| listed["source"] == "modloader/.data")
        .expect("bundle loader data root");
    assert_eq!(tree["kind"], "modloader");
    assert!(tree["target"]
        .as_str()
        .expect("target")
        .starts_with("modloader/100_"));
    assert!(
        !roots.iter().any(|listed| listed["target"] == "modloader"),
        "a bundle's loader tree is not the runtime distribution"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// "Put \"REAL WEAPON SOUNDS\" to your \"modloader\" folder" names the loader
/// as the destination, not as a second source, and the loader-wrapper prefix
/// must not make the source look like a loader container to collapse. The
/// plan keeps `modloader/REAL WEAPON SOUNDS` whole inside the package sandbox.
#[test]
fn a_quoted_destination_after_your_is_not_a_source()
{
    let root = temp_root("quoted-destination");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("weapon-sounds.zip");
    write_zip(
        &package,
        &[
            (
                "modloader/REAL WEAPON SOUNDS/GENRL/Bank_046/sound_001.wav",
                b"wav",
            ),
            (
                "README Installation.txt",
                b"Installation:\n1). Put \"REAL WEAPON SOUNDS\" to your \"modloader\" folder.\n",
            ),
        ],
    );
    run(&root, &["import", &package.display().to_string(), "--game", &game]);
    let info = run(&root, &["mod", "info", "weapon-sounds", "--game", &game, "--json"]);
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    let roots = info["roots"].as_array().expect("roots");
    assert_eq!(roots.len(), 1, "{roots:?}");
    assert_eq!(roots[0]["source"], "modloader/REAL WEAPON SOUNDS");
    assert!(roots[0]["target"]
        .as_str()
        .expect("target")
        .starts_with("modloader/100_"));
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// A live folder that already backs a mod deploys in place. Importing it a
/// second time must not copy the folder into the library (a second managed
/// revision beside it); the preview reports the stored roots and never invites
/// a refresh that would relocate or duplicate the folder.
#[test]
fn a_live_folder_mod_is_not_copied_into_the_library_again()
{
    let root = temp_root("live-folder-guard");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let live = root.join("modloader").join("Live Mod");
    fs::create_dir_all(&live).expect("create live folder");
    fs::write(live.join("live.cs"), b"script").expect("write live file");
    // The first import of a live folder is allowed and copies it into the library.
    run(&root, &["import", &live.display().to_string(), "--game", &game]);
    let copied = root
        .join(".sa-mod-manager")
        .join("library")
        .join("live_mod")
        .join("source")
        .join("live.cs");
    assert_eq!(fs::read(&copied).expect("read copied"), b"script");

    fs::write(live.join("live.cs"), b"edited").expect("edit live file");
    let failure = run_expect_failure(&root, &["import", &live.display().to_string(), "--game", &game]);
    let message = String::from_utf8_lossy(&failure.stderr);
    assert!(message.contains("live folder of the imported mod"), "{message}");
    assert_eq!(
        fs::read(&copied).expect("read copied"),
        b"script",
        "the library copy is not re-staged"
    );

    let preview = run(
        &root,
        &["import", &live.display().to_string(), "--game", &game, "--dry-run"],
    );
    let preview = String::from_utf8_lossy(&preview.stdout);
    assert!(preview.contains("deploy it in place"), "{preview}");
    assert!(preview.contains("mod `live_mod`"), "{preview}");
    assert!(!preview.contains("--refresh-roots"), "{preview}");

    // A stored root whose source no longer exists in the live folder is named.
    let config_path = root
        .join(".sa-mod-manager")
        .join("mods")
        .join("live_mod")
        .join("mod.json");
    let config_text = fs::read_to_string(&config_path).expect("read config");
    let mut config: serde_json::Value =
        serde_json::from_str(&config_text).expect("parse config");
    config["install_roots"][0]["source"] = serde_json::Value::String("gone".to_string());
    fs::write(
        &config_path,
        serde_json::to_string_pretty(&config).expect("serialize config"),
    )
    .expect("write config");
    let preview = run(
        &root,
        &["import", &live.display().to_string(), "--game", &game, "--dry-run"],
    );
    let preview = String::from_utf8_lossy(&preview.stdout);
    assert!(preview.contains("missing source: gone"), "{preview}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// `profile-json <name>` writes a skeleton profile. Run on an existing profile
/// it wrote the skeleton over it, wiping its mods, launch settings and rules.
#[test]
fn profile_json_never_overwrites_an_existing_profile()
{
    let root = temp_root("profile-json-existing");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    run(&root, &["profile-json", "racing", &game]);
    let path = root
        .join(".sa-mod-manager")
        .join("profiles")
        .join("racing.json");
    let mut profile: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).expect("read profile")).expect("parse profile");
    profile["launch_args"] = serde_json::json!(["-windowed"]);
    fs::write(&path, profile.to_string()).expect("write profile");

    let failure = run_expect_failure(&root, &["profile-json", "racing", &game]);

    let message = String::from_utf8_lossy(&failure.stderr);
    assert!(message.contains("already exists"), "{message}");
    let after: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).expect("read profile")).expect("parse profile");
    assert_eq!(after["launch_args"], serde_json::json!(["-windowed"]));
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// `import --dry-run --as-id` previewed the plan under the package's own name,
/// not the id the import would use: another ModLoader folder, and stored
/// option choices looked up under the wrong mod.
#[test]
fn an_import_preview_plans_under_the_requested_id()
{
    let root = temp_root("preview-as-id");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("SkyGFX-4.2b");
    fs::create_dir_all(package.join("CLEO")).expect("create package");
    fs::write(package.join("CLEO").join("sky.cs"), b"script").expect("write package");

    let preview = run(
        &root,
        &[
            "import",
            &package.display().to_string(),
            "--game",
            &game,
            "--as-id",
            "skygfx",
            "--dry-run",
        ],
    );

    let preview = String::from_utf8_lossy(&preview.stdout);
    assert!(
        preview.lines().any(|line| line.trim_end() == "id      : skygfx"),
        "{preview}"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// A masterlist and a userlist passed together are merged like LOOT merges
/// them, so both files' ordering rules apply in one solve.
#[test]
fn repeated_loot_imports_merge_into_one_order()
{
    let root = temp_root("loot-merge");
    let profiles = root.join(".sa-mod-manager").join("profiles");
    fs::create_dir_all(&profiles).expect("create profiles");
    let config = root.join("mod-config.json");
    let document = serde_json::json!({
        "version": 1,
        "name": "merged",
        "game_root": root.display().to_string(),
        "mods": [
            {"id": "low", "enabled": true, "load_order": 0, "config": config.display().to_string()},
            {"id": "middle", "enabled": true, "load_order": 1, "config": config.display().to_string()},
            {"id": "high", "enabled": true, "load_order": 2, "config": config.display().to_string()},
        ]
    });
    fs::write(
        profiles.join("merged.json"),
        serde_json::to_string_pretty(&document).expect("serialize profile"),
    )
    .expect("write profile");
    let master = root.join("masterlist.yaml");
    fs::write(
        &master,
        "plugins:\n  - name: 'high'\n    after: ['middle']\n",
    )
    .expect("write masterlist");
    let user = root.join("userlist.yaml");
    fs::write(&user, "plugins:\n  - name: 'low'\n    after: ['high']\n").expect("write userlist");
    let game = root.to_str().expect("fixture path");
    let output = run(
        &root,
        &[
            "load-order",
            "merged",
            "--game",
            game,
            "--import-loot",
            master.to_str().expect("masterlist path"),
            "--import-loot",
            user.to_str().expect("userlist path"),
            "--apply",
            "--json",
        ],
    );
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse LOOT import report");
    let ids: Vec<&str> = report["order"]
        .as_array()
        .expect("order")
        .iter()
        .map(|entry| entry["id"].as_str().expect("id"))
        .collect();
    assert_eq!(ids, vec!["middle", "high", "low"]);
    assert_eq!(report["rules"], 2);
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// A user compatibility catalog can now scope a `priority_above` rule to a
/// non-SA adapter; the bundled SA rule stays SA-only.
#[test]
fn a_user_catalog_can_order_mods_for_another_game()
{
    let root = temp_root("catalog-adapter");
    fs::write(root.join("GTAIV.exe"), b"exe").expect("write exe");
    let profiles = root.join(".sa-mod-manager").join("profiles");
    fs::create_dir_all(&profiles).expect("create profiles");
    let config = root.join("mod-config.json");
    fs::write(
        profiles.join("iv.json"),
        serde_json::to_string_pretty(&serde_json::json!({
            "version": 1,
            "name": "iv",
            "mods": [
                {"id": "a", "enabled": true, "load_order": 0, "config": config.display().to_string()},
                {"id": "b", "enabled": true, "load_order": 1, "config": config.display().to_string()},
            ]
        }))
        .expect("serialize profile"),
    )
    .expect("write profile");
    let catalog = root.join("catalog.json");
    fs::write(
        &catalog,
        r#"{"rules":[{"id":"iv-order","kind":"priority_above","adapter":"gta-iv","above":"a","below":"b","severity":"error","message":"a loads after b"}]}"#,
    )
    .expect("write catalog");
    let manager_config = root.join("manager-config.json");
    fs::write(
        &manager_config,
        format!(
            r#"{{"compatibility_rules":"{}"}}"#,
            catalog.display().to_string().replace('\\', "\\\\")
        ),
    )
    .expect("write manager config");
    let game = root.to_str().expect("fixture path");
    let output = run(
        &root,
        &[
            "load-order",
            "iv",
            "--game",
            game,
            "--config",
            manager_config.to_str().expect("config path"),
            "--json",
        ],
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("parse order");
    let ids: Vec<&str> = report["order"]
        .as_array()
        .expect("order")
        .iter()
        .map(|entry| entry["id"].as_str().expect("id"))
        .collect();
    assert_eq!(ids, vec!["b", "a"]);
    assert!(report["constraints"]
        .as_array()
        .expect("constraints")
        .iter()
        .any(|constraint| constraint["source"] == "catalog"));
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// Applying a LOOT import stores its edges on the profile, so a later solve
/// that knows nothing about the LOOT file still keeps the imported order.
#[test]
fn an_applied_loot_order_survives_a_later_solve()
{
    let root = temp_root("loot-persist");
    let profiles = root.join(".sa-mod-manager").join("profiles");
    fs::create_dir_all(&profiles).expect("create profiles");
    let config = root.join("mod-config.json");
    let profile_path = profiles.join("kept.json");
    let mut document = serde_json::json!({
        "version": 1,
        "name": "kept",
        "mods": [
            {"id": "low", "enabled": true, "load_order": 0, "config": config.display().to_string()},
            {"id": "middle", "enabled": true, "load_order": 1, "config": config.display().to_string()},
            {"id": "high", "enabled": true, "load_order": 2, "config": config.display().to_string()},
        ]
    });
    fs::write(
        &profile_path,
        serde_json::to_string_pretty(&document).expect("serialize profile"),
    )
    .expect("write profile");
    let user = root.join("userlist.yaml");
    fs::write(&user, "plugins:\n  - name: 'low'\n    after: ['high']\n").expect("write userlist");
    let game = root.to_str().expect("fixture path");
    let output = run(
        &root,
        &[
            "load-order",
            "kept",
            "--game",
            game,
            "--import-loot",
            user.to_str().expect("userlist path"),
            "--apply",
            "--json",
        ],
    );
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse LOOT import report");
    assert!(report["persisted_rules"].as_u64().unwrap_or(0) >= 1);

    document = serde_json::from_str(
        &fs::read_to_string(&profile_path).expect("read updated profile"),
    )
    .expect("parse updated profile");
    for entry in document["mods"].as_array_mut().expect("mods")
    {
        let id = entry["id"].as_str().expect("id");
        entry["load_order"] = serde_json::json!(match id
        {
            "low" => 0,
            "middle" => 1,
            _ => 2,
        });
    }
    fs::write(
        &profile_path,
        serde_json::to_string_pretty(&document).expect("serialize profile"),
    )
    .expect("rewrite profile");
    let output = run(
        &root,
        &["load-order", "kept", "--game", game, "--apply", "--json"],
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("parse order");
    let ids: Vec<&str> = report["order"]
        .as_array()
        .expect("order")
        .iter()
        .map(|entry| entry["id"].as_str().expect("id"))
        .collect();
    assert_eq!(ids, vec!["middle", "high", "low"]);
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn conditional_readme_advice_is_not_stored_as_a_named_conflict()
{
    // The real Proper Fixes readme says "If any mod causes conflict with this
    // one…" and "If you find any bugs…". Those are generic advice, not named
    // incompatibilities; storing them let preflight accuse an unrelated mod
    // whose id shares a word ("original" from "original .ipl files").
    let root = temp_root("readme-advice");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("advice.zip");
    write_zip(
        &package,
        &[
            (
                "Readme (or die).txt",
                b"Proper Fixes\nIf any mod causes conflict with this one, ask the mod author to adapt it. It usually causes conflicts with other mods that replace the game's original .ipl and .ide files.\nIf you find any bugs, make sure it's caused by this mod and not conflict with another one, and let us know.\n",
            ),
            ("Proper Fixes/Additional Models/Loader.txt", b"IDE DATA/MAPS/ProperFixes.ide\n"),
            ("Proper Fixes/models/properfixes.txd", b"txd"),
        ],
    );
    run(&root, &["import", &package.display().to_string(), "--game", &game]);

    let info = run(&root, &["mod", "info", "advice", "--game", &game, "--json"]);
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    let conflicts = info["readme_conflicts"]
        .as_array()
        .expect("readme conflicts");
    assert!(
        conflicts
            .iter()
            .all(|conflict| !conflict["text"].as_str().unwrap_or_default().starts_with("If ")),
        "generic conditional advice is not stored as a named conflict: {conflicts:?}"
    );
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
    let kinds: Vec<&str> = info["roots"]
        .as_array()
        .expect("roots")
        .iter()
        .filter_map(|root| root["kind"].as_str())
        .collect();
    assert_eq!(kinds, vec!["direct-managed", "scripts"], "{kinds:?}");
    let manual = info["manual_payloads"]
        .as_array()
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

/// `game` describes the detected adapter's runtime. GTA IV must not be judged
/// against the SA Mod Loader/CLEO checklist, which made a healthy install look
/// like it was missing every executable and loader.
#[test]
fn game_reports_an_iv_install_without_the_sa_checklist()
{
    let root = temp_root("game-iv");
    let game = root.join("GTAIV");
    fs::create_dir_all(game.join("plugins")).expect("create plugins");
    fs::write(game.join("GTAIV.exe"), b"exe").expect("write exe");
    fs::write(game.join("plugins").join("FusionFix.asi"), b"asi").expect("write plugin");
    let game_text = game.display().to_string();

    let output = run(&root, &["game", "--game", &game_text]);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Game executable"), "{text}");
    assert!(text.contains("GTAIV.exe"), "{text}");
    assert!(text.contains("plugins/"), "{text}");
    assert!(
        !text.contains("Mod Loader ASI") && !text.contains("cleo runtime"),
        "the SA checklist does not describe IV: {text}"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_live_folder_imported_by_a_relative_path_is_still_recognized_from_another_folder()
{
    // The package path was recorded as typed. A live folder imported as
    // `modloader\Live Mod` from the game folder was later resolved against
    // whatever folder the next import ran from, so importing it again from
    // anywhere else no longer saw it was the mod's live folder and copied it
    // into the library a second time.
    let root = temp_root("live-folder-relative");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let live = root.join("modloader").join("Live Mod");
    fs::create_dir_all(&live).expect("create live folder");
    fs::write(live.join("live.cs"), b"script").expect("write live file");
    run(&root, &["import", "modloader\\Live Mod", "--game", &game]);
    let copied = root
        .join(".sa-mod-manager")
        .join("library")
        .join("live_mod")
        .join("source")
        .join("live.cs");
    assert_eq!(fs::read(&copied).expect("read copied"), b"script");

    fs::write(live.join("live.cs"), b"edited").expect("edit live file");
    let elsewhere = root.parent().expect("the fixture sits in a folder");
    let failure = run_expect_failure(elsewhere, &["import", &live.display().to_string(), "--game", &game]);

    let message = String::from_utf8_lossy(&failure.stderr);
    assert!(message.contains("live folder of the imported mod"), "{message}");
    assert_eq!(fs::read(&copied).expect("read copied"), b"script", "the library copy is not re-staged");
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// `dry-install` previews what `install` copies. A package carrying its
/// content in an inner archive (`Nested Car v1.zip` holding `Nested Car.zip`)
/// was previewed from the carrier's own listing, one opaque archive, so the
/// preview showed no operations while the install unpacks the inner archive
/// and installs its content.
#[test]
fn an_install_preview_shows_the_content_of_an_inner_archive()
{
    let root = temp_root("preview-inner-archive");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let inner = root.join("Nested Car.zip");
    write_zip(
        &inner,
        &[
            ("modloader/Nested Car/infernus.dff", b"dff"),
            ("modloader/Nested Car/infernus.txd", b"txd"),
        ],
    );
    let inner_bytes = fs::read(&inner).expect("read inner archive");
    let package = root.join("Nested Car v1.zip");
    write_zip(&package, &[("Nested Car.zip", &inner_bytes)]);

    let preview = run(&root, &["dry-install", &package.display().to_string(), "--game", &game]);

    let preview = String::from_utf8_lossy(&preview.stdout);
    assert!(
        preview.lines().any(|line| line.contains("kind: modloader, files: 2")),
        "the preview plans the inner archive's ModLoader folder: {preview}"
    );
    let scratch = root.join(".sa-mod-manager").join("tmp");
    let leftovers: Vec<String> = fs::read_dir(&scratch)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.file_name().to_string_lossy().to_string())
                .collect()
        })
        .unwrap_or_default();
    assert!(leftovers.is_empty(), "a preview leaves no unpacked scratch: {leftovers:?}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_mistyped_mod_id_is_named_not_reported_as_a_missing_file()
{
    // Commands that read a mod's config by the id typed answered a typo
    // with the operating system's error ("i/o error: open
    // ...\mods\nosuch\mod.json: The system cannot find the path specified.
    // (os error 3)"), where `mod info` and `mod remove` say which mod is not
    // imported.
    let root = temp_root("mistyped_mod_id");
    let game = root.display().to_string();
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &game]);
    let output = root.join("out.wrap").display().to_string();
    let commands: [&[&str]; 6] = [
        &["mod", "version", "nosuch"],
        &["update", "source", "nosuch", "--kind", "manual", "--latest", "1"],
        &["wrap", "export", "nosuch", "--output", &output],
        &["bootstrap-install", "nosuch"],
        &["review", "nosuch", "approved"],
        &["mod", "compat", "nosuch"],
    ];
    for command in commands
    {
        let mut arguments = command.to_vec();
        arguments.extend(["--game", game.as_str()]);
        let refused = run_expect_failure(&root, &arguments);
        let message = String::from_utf8_lossy(&refused.stderr);
        assert!(message.contains("no imported mod `nosuch`"), "{command:?}: {message}");
        assert!(!message.contains("os error"), "{command:?}: {message}");
    }
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_mod_config_added_by_a_relative_path_is_found_from_any_folder()
{
    // profile-add stored the config path as typed. A relative path then
    // named a file relative to wherever the next command ran, so a run
    // started from another folder could not find the mod's config.
    let root = temp_root("relative_mod_config");
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).expect("create game");
    fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = game_root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let configs = root.join("configs");
    let source = configs.join("handmade");
    make_payload(&source, "handmade.asi");
    let config = serde_json::json!({
        "version": 1,
        "id": "handmade",
        "package": source.display().to_string(),
        "source_root": source.display().to_string(),
        "enabled": true,
        "install_roots": [{"source": "payload", "target": ".", "kind": "asi", "enabled": true, "optional": false}]
    });
    fs::write(configs.join("handmade.json"), config.to_string()).expect("write config");
    run(&configs, &["profile-add", "default", "handmade.json", "--game", &game]);

    run(&root, &["prepare-run", "default", "--game", &game]);

    assert!(game_root.join("handmade.asi").is_file(), "the mod deploys from another folder");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn profile_add_takes_an_imported_mod_id_like_the_other_profile_commands()
{
    // profile-enable, profile-remove and the rest name a mod by its id;
    // profile-add took only a mod.json path and answered an id with "mod
    // config <id> does not exist", though the mod was imported.
    let root = temp_root("profile_add_by_id");
    let game = root.display().to_string();
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &game]);
    let source = root.join("source");
    make_payload(&source, "byid.asi");
    write_mod_config(&root, "byid", &source, ".", "asi");

    run(&root, &["profile-add", "default", "byid", "--game", &game]);

    let profile = fs::read_to_string(root.join(".sa-mod-manager").join("profiles").join("default.json"))
        .expect("read profile");
    assert!(profile.contains("\"byid\""), "{profile}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn an_update_that_renames_its_wrapper_folder_keeps_the_profiles_root_choices()
{
    // A package's roots are named by their path in it, and an update that
    // renames its wrapper folder (`Wrapped v1/` to `Wrapped v2/`) renames
    // every root. A profile that had switched `Wrapped v1/scripts` off then
    // held a setting for a root the mod no longer had, and the update
    // switched that content back on.
    let root = temp_root("renamed_wrapper");
    let game = root.display().to_string();
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &game]);
    for version in ["1", "2"]
    {
        let folder = root.join(format!("v{version}"));
        fs::create_dir_all(&folder).expect("create version folder");
        let cleo = format!("Wrapped v{version}/CLEO/a.cs");
        let scripts = format!("Wrapped v{version}/scripts/b.asi");
        write_zip(&folder.join("Wrapped.zip"), &[(cleo.as_str(), b"cleo"), (scripts.as_str(), b"asi")]);
    }
    let package = |version: &str| root.join(format!("v{version}")).join("Wrapped.zip").display().to_string();
    run(&root, &["import", &package("1"), "--game", &game]);
    run(&root, &["profile-add", "default", "wrapped", "--game", &game]);
    run(&root, &["profile-root", "default", "wrapped", "Wrapped v1/scripts", "off", "--game", &game]);

    run(&root, &["import", &package("2"), "--game", &game]);

    let plan = run(&root, &["plan-run", "default", "--game", &game]);
    let plan = String::from_utf8_lossy(&plan.stdout);
    assert!(plan.contains("Wrapped v2/CLEO"), "{plan}");
    assert!(!plan.contains("Wrapped v2/scripts"), "the switched-off root stays off: {plan}");
    let preflight = run(&root, &["preflight", "default", "--game", &game]);
    let preflight = String::from_utf8_lossy(&preflight.stdout);
    assert!(!preflight.contains("matches no root"), "no setting is left behind: {preflight}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn rolling_an_update_back_keeps_the_profiles_root_choices()
{
    // A rollback restores the captured version's roots, named by the old
    // wrapper folder (`Wrapped v1/`). Each profile's switch had moved to
    // the update's names (`Wrapped v2/scripts`), and the rollback left it
    // there: the switched-off root came back on, as an update once did.
    let root = temp_root("rollback_renamed_wrapper");
    let game = root.display().to_string();
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &game]);
    for version in ["1", "2"]
    {
        let folder = root.join(format!("v{version}"));
        fs::create_dir_all(&folder).expect("create version folder");
        let cleo = format!("Wrapped v{version}/CLEO/a.cs");
        let scripts = format!("Wrapped v{version}/scripts/b.asi");
        write_zip(&folder.join("Wrapped.zip"), &[(cleo.as_str(), b"cleo"), (scripts.as_str(), b"asi")]);
    }
    let package = |version: &str| root.join(format!("v{version}")).join("Wrapped.zip").display().to_string();
    run(&root, &["import", &package("1"), "--game", &game]);
    run(&root, &["profile-add", "default", "wrapped", "--game", &game]);
    run(&root, &["profile-root", "default", "wrapped", "Wrapped v1/scripts", "off", "--game", &game]);
    run(&root, &["import", &package("2"), "--game", &game]);

    run(&root, &["mod", "rollback", "wrapped", "--yes", "--game", &game]);

    let plan = run(&root, &["plan-run", "default", "--game", &game]);
    let plan = String::from_utf8_lossy(&plan.stdout);
    assert!(plan.contains("Wrapped v1/CLEO"), "the captured version is back: {plan}");
    assert!(!plan.contains("Wrapped v1/scripts"), "the switched-off root stays off: {plan}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn an_update_that_renames_its_wrapper_folder_keeps_the_chosen_option()
{
    // The option a mod was imported with is stored by its path in the
    // package (`Opt v1/Option B - Blue`). An update that renamed the
    // wrapper folder (`Opt v2/`) re-imported with the stored v1 path, which
    // named nothing: the mod kept no install root and installed nothing.
    let root = temp_root("renamed_wrapper_option");
    let game = root.display().to_string();
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &game]);
    for version in ["1", "2"]
    {
        let folder = root.join(format!("v{version}"));
        fs::create_dir_all(&folder).expect("create version folder");
        let red = format!("Opt v{version}/Option A - Red/CLEO/car.cs");
        let blue = format!("Opt v{version}/Option B - Blue/CLEO/car.cs");
        write_zip(&folder.join("Opt.zip"), &[(red.as_str(), b"red"), (blue.as_str(), b"blue")]);
    }
    let package = |version: &str| root.join(format!("v{version}")).join("Opt.zip").display().to_string();
    run(&root, &["import", &package("1"), "--include", "Opt v1/Option B - Blue", "--game", &game]);

    run(&root, &["import", &package("2"), "--game", &game]);

    let config = fs::read_to_string(root.join(".sa-mod-manager").join("mods").join("opt").join("mod.json"))
        .expect("read mod config");
    let config: serde_json::Value = serde_json::from_str(&config).expect("parse mod config");
    let sources: Vec<&str> = config["install_roots"]
        .as_array()
        .expect("roots")
        .iter()
        .filter_map(|root| root["source"].as_str())
        .collect();
    assert_eq!(sources, vec!["Opt v2/Option B - Blue/CLEO"], "the chosen option installs: {config}");
    assert_eq!(config["included_options"], serde_json::json!(["Opt v2/Option B - Blue"]), "{config}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn an_update_that_drops_the_chosen_option_says_so()
{
    // A mod imported with an option, updated to a version that no longer
    // has it, re-imported with the stored choice, which named nothing. The
    // plan knew (`--include ... names nothing`), but the import printed only
    // "imported", and the mod went on with no install root at all.
    let root = temp_root("dropped_option");
    let game = root.display().to_string();
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &game]);
    let first = root.join("v1");
    let second = root.join("v2");
    fs::create_dir_all(&first).expect("create v1");
    fs::create_dir_all(&second).expect("create v2");
    write_zip(
        &first.join("Opt.zip"),
        &[("Opt/Option A/CLEO/car.cs", b"a"), ("Opt/Option B/CLEO/car.cs", b"b")],
    );
    write_zip(
        &second.join("Opt.zip"),
        &[("Opt/Option A/CLEO/car.cs", b"a"), ("Opt/Option C/CLEO/car.cs", b"c")],
    );
    run(&root, &["import", &first.join("Opt.zip").display().to_string(), "--include", "Opt/Option B", "--game", &game]);

    let output = run(&root, &["import", &second.join("Opt.zip").display().to_string(), "--game", &game]);

    let text = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    assert!(text.contains("Opt/Option B") && text.contains("names nothing"), "{text}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn dev_link_takes_the_targets_a_root_can_have_and_never_the_game_as_its_source()
{
    // `dev-link --target .` (an ASI under development, which loads from the
    // game folder) was refused as "compose target `.` names no file", while
    // `--target C:/Windows` and `--target .sa-mod-manager/profiles` were
    // accepted, for every later run to refuse or skip. A source of the game
    // folder itself, or of the manager's state, was accepted too: a run
    // would copy the whole game, its journals and backups included, into
    // the target folder.
    let root = temp_root("dev_link_paths");
    let game = root.join("game");
    fs::create_dir_all(&game).expect("create game");
    fs::write(game.join("gta_sa.exe"), b"exe").expect("write exe");
    let game_text = game.display().to_string();
    run(&root, &["init", "--game", &game_text]);
    let work = root.join("work").join("Plugin");
    fs::create_dir_all(&work).expect("create work folder");
    fs::write(work.join("plugin.asi"), b"asi").expect("write plugin");
    let work_text = work.display().to_string();

    run(&root, &["dev-link", &work_text, "--profile", "default", "--target", ".", "--id", "rootplugin", "--game", &game_text]);

    for target in ["C:/Windows", ".sa-mod-manager/profiles"]
    {
        run_failing(&root, &["dev-link", &work_text, "--profile", "default", "--target", target, "--id", "bad", "--game", &game_text]);
    }
    let state = game.join(".sa-mod-manager").display().to_string();
    for source in [&game_text, &state]
    {
        run_failing(&root, &["dev-link", source, "--profile", "default", "--target", "CLEO", "--id", "self", "--game", &game_text]);
    }
    let plan = run(&root, &["plan-run", "default", "--game", &game_text]);
    let plan = String::from_utf8_lossy(&plan.stdout);
    assert!(plan.contains("would copy: 1 file(s)"), "only the plugin deploys: {plan}");
    fs::remove_dir_all(&root).expect("remove fixture");
}
