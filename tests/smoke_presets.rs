//! Preset smoke tests: ReShade/ENB-style config inspection, mixing, recipes and
//! profile-level remixing, run through the real binary against temp folders.

mod harness;

use std::fs;

use harness::*;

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
fn preset_mix_preserves_a_legacy_code_page_base()
{
    // ENB/ReShade presets are often saved in Windows-1252. Reading them as
    // UTF-8 failed outright; mixing must both accept them and write the output
    // back in the same code page rather than silently turning it into UTF-8.
    let root = temp_root("preset-cp1252");
    let base = root.join("enbseries.ini");
    let mut base_bytes = b"[GENERAL]\r\nName=Animac".to_vec();
    base_bytes.push(0xE7);
    base_bytes.push(0xE3);
    base_bytes.extend_from_slice(b"o\r\nKey=1\r\n");
    fs::write(&base, &base_bytes).expect("write base fixture");
    let overlay = root.join("overlay.ini");
    fs::write(&overlay, "[GENERAL]\nKey=2\n").expect("write overlay fixture");

    let difference = run(
        &root,
        &[
            "preset",
            "diff",
            base.to_str().expect("base path"),
            overlay.to_str().expect("overlay path"),
        ],
    );
    assert!(
        String::from_utf8_lossy(&difference.stdout).contains("Key"),
        "a legacy code page diagnosis still diffs: {}",
        String::from_utf8_lossy(&difference.stdout)
    );

    let output = run(
        &root,
        &[
            "preset",
            "mix",
            base.to_str().expect("base path"),
            overlay.to_str().expect("overlay path"),
            "--output",
            "mixed.ini",
            "--only",
            "GENERAL/Key",
        ],
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("applied: 1"));
    let mixed = fs::read(root.join("mixed.ini")).expect("read mixed bytes");
    assert!(
        mixed
            .windows(2)
            .any(|pair| pair == [0xE7, 0xE3]),
        "the cp1252 bytes survive the mix: {mixed:02X?}"
    );
    assert!(
        String::from_utf8_lossy(&mixed).contains("Key=2"),
        "the selected setting is applied"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn preset_mix_refuses_a_value_the_base_code_page_cannot_hold()
{
    // A cp1252 base cannot represent a Greek omega; writing it as `?` would
    // silently corrupt the value the user asked to take from the overlay.
    let root = temp_root("preset-cp1252-unrepresentable");
    let base = root.join("enbseries.ini");
    let mut base_bytes = b"[GENERAL]\r\nKey=1\r\n".to_vec();
    base_bytes.push(0xE7);
    base_bytes.extend_from_slice(b"\r\n");
    fs::write(&base, &base_bytes).expect("write base fixture");
    let overlay = root.join("overlay.ini");
    fs::write(&overlay, "[GENERAL]\nKey=Ω\n").expect("write overlay fixture");

    let failure = run_expect_failure(
        &root,
        &[
            "preset",
            "mix",
            base.to_str().expect("base path"),
            overlay.to_str().expect("overlay path"),
            "--output",
            "out.ini",
            "--only",
            "GENERAL/Key",
        ],
    );
    let message = format!(
        "{}{}",
        String::from_utf8_lossy(&failure.stdout),
        String::from_utf8_lossy(&failure.stderr)
    );
    assert!(message.contains("Windows-1252"), "{message}");
    assert!(message.contains("U+03A9"), "{message}");
    assert!(
        !root.join("out.ini").exists(),
        "a refused mix writes nothing"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// The three preset mods: id, source folder and load order.
const SAMPLE_PRESET_MODS: [(&str, &str, i32); 3] = [
    ("alpha", "alpha_src", 100),
    ("beta", "beta_src", 200),
    ("gamma", "gamma_src", 50),
];

#[test]
fn preset_mix_profile_records_chosen_overlay_values_as_patches()
{
    let root = temp_root("preset-mix-profile");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let alpha = root.join("alpha_src");
    let beta = root.join("beta_src");
    let gamma = root.join("gamma_src");
    fs::create_dir_all(&alpha).expect("create fixture");
    fs::create_dir_all(&beta).expect("create fixture");
    fs::create_dir_all(&gamma).expect("create fixture");
    fs::write(alpha.join("ReShade.ini"), "[GENERAL]\nKey=alpha\nShared=1\n")
        .expect("write fixture");
    fs::write(beta.join("ReShade.ini"), "[GENERAL]\nKey=beta\nShared=1\n")
        .expect("write fixture");
    fs::write(
        gamma.join("ReShade.ini"),
        "[GENERAL]\nKey=gamma\nThird=3\n",
    )
    .expect("write fixture");
    let state = root.join(".sa-mod-manager");
    let mut config_paths = Vec::new();
    for (id, folder, load_order) in SAMPLE_PRESET_MODS
    {
        let source = root.join(folder);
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
            r#"{{"version":1,"name":"p","mods":[{{"id":"alpha","enabled":true,"load_order":100,"config":"{}"}},{{"id":"beta","enabled":true,"load_order":200,"config":"{}"}},{{"id":"gamma","enabled":true,"load_order":50,"config":"{}"}}]}}"#,
            config_paths[0].1.display().to_string().replace('\\', "\\\\"),
            config_paths[1].1.display().to_string().replace('\\', "\\\\"),
            config_paths[2].1.display().to_string().replace('\\', "\\\\")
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

    // An ordered recipe takes values from more than one losing provider: the
    // first pick's key, then the second pick's value for the same key, exactly
    // like `preset mix-plan` applied to a file.
    let recipe = root.join("mix-plan.json");
    fs::write(
        &recipe,
        r#"{"version":1,"picks":[{"from":"alpha","only":["GENERAL/Key"]},{"from":"gamma"}]}"#,
    )
    .expect("write plan");
    let planned = run(
        &root,
        &[
            "preset",
            "mix-profile",
            "--target",
            "ReShade.ini",
            "--plan",
            recipe.to_str().expect("path"),
            "--profile",
            "p",
            "--game",
            root_text,
            "--dry-run",
            "--json",
        ],
    );
    let planned: serde_json::Value =
        serde_json::from_slice(&planned.stdout).expect("parse preset mix plan");
    assert_eq!(planned["picks"].as_array().map(Vec::len), Some(2));
    assert_eq!(planned["picks"][0]["overlay_mod"], "alpha");
    assert_eq!(planned["picks"][1]["overlay_mod"], "gamma");
    // The mix above already patched alpha's Key into the deployed file, so
    // the first pick changes nothing a run writes; only gamma's Key does.
    assert_eq!(planned["picks"][0]["operations"], 0);
    assert_eq!(planned["picks"][1]["operations"], 1);
    assert_eq!(planned["operations"], 1);
    assert_eq!(planned["applied"], false);
    run(
        &root,
        &[
            "preset",
            "mix-profile",
            "--target",
            "ReShade.ini",
            "--plan",
            recipe.to_str().expect("path"),
            "--profile",
            "p",
            "--game",
            root_text,
        ],
    );
    let after_plan = run(&root, &["profile-patches", "p", "--json", "--game", root_text]);
    let after_plan = String::from_utf8_lossy(&after_plan.stdout);
    assert_eq!(after_plan.matches("set-key").count(), 2, "{after_plan}");

    let saved = root.join("saved-mix-plan.json");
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
            "--save-plan",
            saved.to_str().expect("path"),
            "--profile",
            "p",
            "--game",
            root_text,
            "--dry-run",
        ],
    );
    let saved_text = fs::read_to_string(&saved).expect("read saved plan");
    assert!(saved_text.contains("\"from\": \"alpha\""), "{saved_text}");
    assert!(saved_text.contains("GENERAL/Key"), "{saved_text}");
    fs::remove_dir_all(&root).expect("remove fixture");
}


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
    let id = listed[0]["id"].as_str().expect("mod id").to_string();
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
        before["available_options"].as_array().expect("options").len(),
        2
    );
    assert!(before["included_options"].as_array().expect("options").is_empty());
    assert!(before["install_roots"].as_array().expect("roots").is_empty());

    run(&root, &["option", &id, "AsiVersion", "on", "--game", &game]);
    let selected = read_config();
    assert_eq!(selected["included_options"][0], "AsiVersion");
    let roots = selected["install_roots"].as_array().expect("roots");
    assert_eq!(roots.len(), 1);
    assert_eq!(roots[0]["source"], "AsiVersion");
    assert_eq!(roots[0]["target"], ".");
    assert_eq!(selected["enabled"], true);
    assert_eq!(selected["review"], "auto");
    let info = run(&root, &["mod", "info", &id, "--game", &game]);
    let info = String::from_utf8_lossy(&info.stdout);
    assert!(
        info.contains("selected: AsiVersion"),
        "mod info names the selected option: {info}"
    );

    run(&root, &["option", &id, "AsiVersion", "off", "--game", &game]);
    let cleared = read_config();
    assert!(cleared["included_options"].as_array().expect("options").is_empty());
    assert!(cleared["install_roots"].as_array().expect("roots").is_empty());
    assert_eq!(
        cleared["enabled"], true,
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

#[test]
fn profile_show_names_the_online_policy()
{
    let root = temp_root("profile-online-show");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let shown = run(&root, &["profile-show", "default", "--game", &game]);
    let shown = String::from_utf8_lossy(&shown.stdout);
    assert!(shown.contains("online : unspecified"), "{shown}");
    run(
        &root,
        &["profile-online", "default", "online", "--game", &game],
    );
    let shown = run(&root, &["profile-show", "default", "--game", &game]);
    let shown = String::from_utf8_lossy(&shown.stdout);
    assert!(shown.contains("online : online"), "{shown}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// A package carrying an archive inside it is opaque to the archive listing;
/// extraction flattens the inner payload, and the import must plan from the
/// deployed source rather than record the carrier as a manual step.
#[test]
fn a_nested_archive_package_imports_its_flattened_content()
{
    use std::io::Write;
    let root = temp_root("nested-import");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);

    let inner = root.join("inner.zip");
    let mut zip = zip::ZipWriter::new(fs::File::create(&inner).expect("create inner"));
    zip.start_file(
        "CLEO/nested.cs",
        zip::write::SimpleFileOptions::default(),
    )
    .expect("start inner");
    zip.write_all(b"script").expect("write inner");
    zip.finish().expect("finish inner");

    let outer = root.join("outer.zip");
    let mut zip = zip::ZipWriter::new(fs::File::create(&outer).expect("create outer"));
    zip.start_file(
        "Pack/inner.zip",
        zip::write::SimpleFileOptions::default(),
    )
    .expect("start outer");
    zip.write_all(&fs::read(&inner).expect("read inner"))
        .expect("write outer");
    zip.finish().expect("finish outer");

    run(
        &root,
        &["import", outer.to_str().expect("outer path"), "--game", &game],
    );
    let listed = run(&root, &["mod", "list", "--json", "--game", &game]);
    let listed: serde_json::Value = serde_json::from_slice(&listed.stdout).expect("parse mods");
    let id = listed[0]["id"].as_str().expect("mod id");
    let config: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(
            root.join(".sa-mod-manager")
                .join("mods")
                .join(id)
                .join("mod.json"),
        )
        .expect("read config"),
    )
    .expect("parse config");
    let roots = config["install_roots"].as_array().expect("roots");
    assert_eq!(roots.len(), 1, "the flattened CLEO folder is a root: {config}");
    assert_eq!(roots[0]["source"], "Pack/CLEO");
    assert_eq!(roots[0]["target"], "CLEO");
    assert!(
        config["manual_payloads"].as_array().expect("steps").is_empty(),
        "the carrier is no longer a manual step: {config}"
    );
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
    assert_eq!(
        payloads.len(),
        3,
        "only the base pair and the unrecognised FiveM tree apply before the option is chosen"
    );
    assert_eq!(payload("Install.oiv")["tool"], "OpenIV");
    assert_eq!(payload("Uninstall.oiv")["tool"], "uninstall");
    assert_eq!(payload("FiveM")["tool"], "manual placement");
    let options: Vec<&str> = info["available_options"]
        .as_array()
        .expect("options")
        .iter()
        .filter_map(|option| option.as_str())
        .collect();
    assert!(options.contains(&"Optional Traffic Edits"));
    run(
        &root,
        &["option", "drivev", "Optional Traffic Edits", "on", "--game", &game],
    );
    let info = run(&root, &["mod", "info", "drivev", "--game", &game, "--json"]);
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    let payloads = info["manual_payloads"].as_array().expect("manual payloads");
    assert_eq!(payloads.len(), 5, "the traffic edit adds its install/restore pair");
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
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// Workshop discovery follows the install's own Steam library, not whichever
/// library happens to be registered first: the game may live on another drive.
#[test]
fn steam_workshop_reads_the_library_the_install_lives_in()
{
    let root = temp_root("workshop-library");
    let library = root.join("SteamLibrary");
    let game = library.join("steamapps").join("common").join("GTA SA");
    fs::create_dir_all(&game).expect("create game dir");
    fs::write(game.join("gta_sa.exe"), b"exe").expect("write exe");
    let workshop = library.join("steamapps").join("workshop");
    fs::create_dir_all(&workshop).expect("create workshop dir");
    fs::write(
        workshop.join("appworkshop_12120.acf"),
        "\"AppWorkshop\"\n{\n\t\"appid\"\t\t\"12120\"\n\t\"WorkshopItemsInstalled\"\n\t{\n\t\t\"123456\"\n\t\t{\n\t\t\t\"size\"\t\"42\"\n\t\t\t\"timeupdated\"\t\"1700000000\"\n\t\t\t\"manifest\"\t\"7\"\n\t\t}\n\t}\n}\n",
    )
    .expect("write workshop manifest");
    let game_text = game.display().to_string();
    let output = run(
        &root,
        &["steam", "workshop", "12120", "--install", &game_text],
    );
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("1 item(s)"), "{text}");
    assert!(text.contains("42 byte(s)"), "{text}");
    assert!(text.contains(library.to_str().expect("library path")), "{text}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// A readme that says to extract the files from an ENB variant folder places
/// that folder's contents at the game root. The engine-file routing must not
/// add a second per-file operation for content the folder already installs.
#[test]
fn enb_folder_install_does_not_duplicate_engine_file_roots()
{
    let root = temp_root("enb-folder");
    let game = root.join("GTAIV");
    fs::create_dir_all(&game).expect("create game dir");
    fs::write(game.join("GTAIV.exe"), b"exe").expect("write exe");
    let game_text = game.display().to_string();
    run(&root, &["init", "--game", &game_text]);
    let package = root.join("wrapper.zip");
    write_zip(
        &package,
        &[
            (
                "Readme.txt",
                b"Extract files from folder WrapperVersion to your game folder.",
            ),
            ("WrapperVersion/d3d9.dll", b"proxy"),
            ("WrapperVersion/enbseries.ini", b"[GLOBAL]"),
            ("WrapperVersion/enbbloom.fx", b"shader"),
        ],
    );
    run(
        &root,
        &[
            "import",
            package.to_str().expect("path"),
            "--game",
            &game_text,
            "--include",
            "WrapperVersion",
        ],
    );
    let info = run(
        &root,
        &["mod", "info", "wrapper", "--game", &game_text, "--json"],
    );
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    let roots = info["roots"].as_array().expect("roots");
    assert_eq!(
        roots.len(),
        1,
        "one folder root, not one per engine file: {info}"
    );
    assert_eq!(roots[0]["source"], "WrapperVersion");
    assert_eq!(
        roots[0]["target"], ".",
        "the folder's files land beside the executable, not in a WrapperVersion subfolder"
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
        config["included_options"],
        serde_json::json!(["Loadscreens 2K Definitive"]),
        "the refused selection is not written"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}


/// ENB engine files named once in a package belong beside the game executable,
/// not in a manual-steps list.
#[test]
fn unique_enb_engine_files_are_routed_to_the_game_root()
{
    let root = temp_root("enb-root");
    let game = root.join("GTAIV");
    fs::create_dir_all(&game).expect("create game dir");
    fs::write(game.join("GTAIV.exe"), b"exe").expect("write exe");
    let game_text = game.display().to_string();
    run(&root, &["init", "--game", &game_text]);
    let package = root.join("enb.zip");
    write_zip(
        &package,
        &[
            ("enbseries.ini", b"[GLOBAL]"),
            ("enbbloom.fx", b"shader"),
            ("enbclouds.bmp", b"texture"),
        ],
    );
    run(
        &root,
        &["import", package.to_str().expect("path"), "--game", &game_text],
    );
    let info = run(
        &root,
        &["mod", "info", "enb", "--game", &game_text, "--json"],
    );
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    let roots = info["roots"].as_array().expect("roots");
    let root_for = |source: &str| {
        roots
            .iter()
            .find(|root| root["source"] == source)
            .unwrap_or_else(|| panic!("root {source} listed: {info}"))
    };
    for source in unique_enb_engine_files_are_routed_to_the_game_root_cases()
    {
        assert_eq!(root_for(source)["target"], ".");
        assert_eq!(root_for(source)["kind"], "direct-managed");
    }
    assert!(info["manual_payloads"]
        .as_array()
        .expect("steps")
        .is_empty());
    fs::remove_dir_all(&root).expect("remove fixture");
}


/// Cases for `unique_enb_engine_files_are_routed_to_the_game_root`, declared apart from the logic that reads them.
fn unique_enb_engine_files_are_routed_to_the_game_root_cases() -> Vec<&'static str>
{
    return vec!["enbseries.ini", "enbbloom.fx", "enbclouds.bmp"];
}
/// A ReShade shader distribution's root `Shaders`/`Textures` folders belong
/// under `reshade-shaders/`, not at the game root or in a manual-step list.
#[test]
fn reshade_shader_folders_are_routed_under_reshade_shaders()
{
    let root = temp_root("reshade-shaders");
    fs::write(root.join("GTA5.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("reshade.zip");
    write_zip(
        &package,
        &[
            ("Shaders/rtgi.fx", b"shader"),
            ("Shaders/RTGI/common.fxh", b"include"),
            ("Textures/noise.png", b"texture"),
        ],
    );
    run(
        &root,
        &["import", package.to_str().expect("path"), "--game", &game],
    );
    let info = run(
        &root,
        &["mod", "info", "reshade", "--game", &game, "--json"],
    );
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    let roots = info["roots"].as_array().expect("roots");
    let root_for = |source: &str| {
        roots
            .iter()
            .find(|root| root["source"] == source)
            .unwrap_or_else(|| panic!("root {source} listed: {info}"))
    };
    assert_eq!(root_for("Shaders")["target"], "reshade-shaders/Shaders");
    assert_eq!(root_for("Shaders")["kind"], "direct-managed");
    assert_eq!(root_for("Textures")["target"], "reshade-shaders/Textures");
    assert!(info["manual_payloads"]
        .as_array()
        .expect("steps")
        .is_empty());
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// A ReShade preset ships its `reshade-shaders` tree ready-made, usually
/// under the preset's own folder. Only root-level `Shaders`/`Textures` folders
/// were recognised, so the tree was left to place by hand and the preset ran
/// without its shaders.
#[test]
fn a_ready_reshade_shaders_tree_installs_by_name()
{
    let root = temp_root("reshade-tree");
    fs::write(root.join("GTA5.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("preset.zip");
    write_zip(
        &package,
        &[
            ("Preset/reshade-shaders/Shaders/Bloom.fx", b"shader"),
            ("Preset/reshade-shaders/Shaders/Common.fxh", b"include"),
            ("Preset/reshade-shaders/Textures/lut.png", b"texture"),
            ("Preset/ReShade.ini", b"[GENERAL]"),
        ],
    );
    run(&root, &["import", package.to_str().expect("path"), "--game", &game]);
    let info = run(&root, &["mod", "info", "preset", "--game", &game, "--json"]);
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    let roots = info["roots"].as_array().expect("roots");
    let tree = roots
        .iter()
        .find(|root| root["source"] == "Preset/reshade-shaders")
        .unwrap_or_else(|| panic!("the tree is a root: {info}"));
    assert_eq!(tree["target"], "reshade-shaders", "{info}");
    assert!(info["manual_payloads"].as_array().expect("steps").is_empty(), "{info}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// A readme that says "copy everything from <folder>" still places the loose
/// files beside a loader subtree that has its own, more specific destination.
#[test]
fn a_readme_folder_root_installs_files_outside_the_specific_roots()
{
    let root = temp_root("readme-residual");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("pack.zip");
    write_zip(
        &package,
        &[
            ("To GTA Root Folder/modloader/Mod/Effects.asi", b"asi"),
            ("To GTA Root Folder/alsoft.ini", b"[general]"),
            (
                "Readme.txt",
                b"Copy everything from the folder \"To GTA Root Folder\" into your GTA San Andreas directory.\n",
            ),
        ],
    );
    run(
        &root,
        &["import", package.to_str().expect("path"), "--game", &game],
    );
    let info = run(
        &root,
        &["mod", "info", "pack", "--game", &game, "--json"],
    );
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    let roots = info["roots"].as_array().expect("roots");
    assert!(
        roots.iter().any(|root| root["source"]
            .as_str()
            .is_some_and(|source| source.ends_with("alsoft.ini"))
            && root["target"] == "."),
        "the loose config installs at the game root: {info}"
    );
    assert!(
        roots.iter().any(|root| root["source"]
            .as_str()
            .is_some_and(|source| source.contains("modloader"))),
        "the loader subtree keeps its own root: {info}"
    );
    assert!(info["manual_payloads"]
        .as_array()
        .expect("steps")
        .is_empty());
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// A readme that names only some game folders still leaves the others in the
/// game tree: text/ beside the named models/ and data/ is not manual.
#[test]
fn an_unmentioned_game_directory_keeps_its_files_after_readme_refinement()
{
    let root = temp_root("readme-remainder");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("pack.zip");
    write_zip(
        &package,
        &[
            ("models/player.dff", b"model"),
            ("data/handling.cfg", b"data"),
            ("text/american.gxt", b"text"),
            (
                "Readme.txt",
                b"Drag and drop \"models, data\" folders into your game folder.\n",
            ),
        ],
    );
    run(
        &root,
        &["import", package.to_str().expect("path"), "--game", &game],
    );
    let info = run(
        &root,
        &["mod", "info", "pack", "--game", &game, "--json"],
    );
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    let roots = info["roots"].as_array().expect("roots");
    assert!(
        roots.iter().any(|root| root["source"] == "text"
            && root["target"]
                .as_str()
                .is_some_and(|target| target.ends_with("/text"))),
        "the unmentioned text directory keeps its files: {info}"
    );
    assert!(info["manual_payloads"]
        .as_array()
        .expect("steps")
        .is_empty());
    fs::remove_dir_all(&root).expect("remove fixture");
}
