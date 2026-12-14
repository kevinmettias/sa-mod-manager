/// Fixture load orders: the preflight under judgment is what these name.
const FIRST_LOAD_ORDER: i32 = 100;
const SECOND_LOAD_ORDER: i32 = 200;
const THIRD_LOAD_ORDER: i32 = 300;

use super::preflight_profile;
use crate::prelude::{
    FixtureValue, ForceMode,
    ProfileJson, ProfileModEntry, env, fs, state_directory, unix_now, write_profile_json,
};
use crate::workspace::compat::{CompatFinding, CompatFix};

#[test]
fn a_compat_blocker_names_the_mods_and_the_fix_command()
{
    use super::compat_finding_line;
    let finding = CompatFinding {
        rule: "immersive-weapons-rosa-weapon-dat".to_string(),
        kind: "ignore_file".to_string(),
        severity: "error".to_string(),
        message: "Immersive Weapons requires RoSA's weapon.dat to be ignored.".to_string(),
        evidence: vec!["enabled: immersive_weapons_pack-1, rosa_evolved_june".to_string()],
        fix: Some(CompatFix {
            kind: "ignore_file".to_string(),
            file: Some("weapon.dat".to_string()),
            above: None,
            below: None,
        }),
    };
    let line = compat_finding_line(&finding, "stress-test");
    assert!(
        line.contains("immersive_weapons_pack-1, rosa_evolved_june"),
        "the blocker names the matched mods: {line}"
    );
    assert!(
        line.contains("profile-ignore stress-test weapon.dat"),
        "the blocker names the command that clears it: {line}"
    );

    let conflict = CompatFinding {
        rule: "storyline-proper-fixes".to_string(),
        kind: "conflict".to_string(),
        severity: "error".to_string(),
        message: "Storyline Improvement and Proper Fixes both replace the mission script; do not enable both.".to_string(),
        evidence: vec![
            "enabled: proper_fixes_for_rosa_evolved, storyline_improvement-2952".to_string(),
        ],
        fix: None,
    };
    let line = compat_finding_line(&conflict, "stress-test");
    assert!(
        line.contains("profile-disable stress-test <id>"),
        "a conflict names the command that resolves it: {line}"
    );
}

#[test]
fn a_selected_option_root_deploys_even_when_marked_optional()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-optional-selected-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let source = state.join("library").join("font").join("source");
    fs::create_dir_all(source.join("1080p +").join("data")).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    fs::write(source.join("1080p +").join("data").join("fonts.dat"), b"font")
        .fixture("write fixture");
    let config_path = state.join("mods").join("font").join("mod.json");
    fs::create_dir_all(config_path.parent().fixture("config parent"))
        .fixture("create fixture");
    fs::write(
        &config_path,
        format!(
            r#"{{"version":1,"id":"font","package":"x","source_root":"{}","enabled":true,"shape":"mixed","review":"auto","included_options":["1080p +"],"install_roots":[{{"source":"1080p +/data/fonts.dat","target":"modloader/100_font","kind":"modloader","enabled":true,"optional":true}}],"available_options":["720p","1080p +"]}}"#,
            source.display().to_string().replace('\\', "\\\\")
        ),
    )
    .fixture("write fixture");
    let mut profile = ProfileJson {
        name: "p".to_string(),
        ..Default::default()
    };
    profile.mods.push(ProfileModEntry {
        id: "font".to_string(),
        enabled: true,
        load_order: FIRST_LOAD_ORDER,
        config: config_path,
        root_overrides: std::collections::BTreeMap::new(),
    });
    write_profile_json(&root, &profile).fixture("write profile");

    let report = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
    assert!(
        !report
            .warnings
            .iter()
            .any(|warning| warning.contains("installs nothing")),
        "a selected option root is deployable: {:?}",
        report.warnings
    );
    assert!(
        !report
            .warnings
            .iter()
            .any(|warning| warning.contains("source is missing")),
        "its source is checked like any other root: {:?}",
        report.warnings
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn an_enabled_mod_with_only_unselected_options_warns_that_it_installs_nothing()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-no-content-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let source = state.join("library").join("font").join("source");
    fs::create_dir_all(&source).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let config_path = state.join("mods").join("font").join("mod.json");
    fs::create_dir_all(config_path.parent().fixture("config parent"))
        .fixture("create fixture");
    fs::write(
        &config_path,
        format!(
            r#"{{"version":1,"id":"font","package":"x","source_root":"{}","enabled":true,"shape":"mixed","review":"auto","install_roots":[],"available_options":["720p","1080p +","1440p","2160p"],"manual_payloads":[{{"path":"720p","tool":"manual placement","reason":"unrecognised option content"}}]}}"#,
            source.display().to_string().replace('\\', "\\\\")
        ),
    )
    .fixture("write fixture");
    let mut profile = ProfileJson {
        name: "p".to_string(),
        ..Default::default()
    };
    profile.mods.push(ProfileModEntry {
        id: "font".to_string(),
        enabled: true,
        load_order: FIRST_LOAD_ORDER,
        config: config_path,
        root_overrides: std::collections::BTreeMap::new(),
    });
    write_profile_json(&root, &profile).fixture("write profile");

    let report = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
    assert!(
        report.warnings.iter().any(|warning| {
            warning.contains("installs nothing") && warning.contains("720p")
        }),
        "an option-only mod with no selection is called out: {:?}",
        report.warnings
    );
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.contains("option font <option> on")),
        "the warning names the command that fixes it: {:?}",
        report.warnings
    );
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.contains("… 1 more")),
        "choices past the third are counted: {:?}",
        report.warnings
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_winner_rule_is_judged_like_the_run_applies_it()
{
    // A run lets a winner rule decide only among a file's providers: a rule
    // naming a mod that lacks the file decides nothing and the file goes by
    // load order. Preflight still blocked such profiles ("provides none ...
    // no mod would copy them", "winner patterns disagree") for runs that
    // copy every file.
    for winners in winner_case_tables()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-winner-scope-{}-{}-{}",
            std::process::id(),
            unix_now(),
            winners.as_object().map(|map| map.len()).unwrap_or(0)
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        let data_mod_value_3 = data_mod(&root, "a", &["handling.cfg"], FIRST_LOAD_ORDER);
        profile.mods.push(data_mod_value_3);
        let data_mod_value_2 = data_mod(&root, "c", &["handling.cfg"], SECOND_LOAD_ORDER);
        profile.mods.push(data_mod_value_2);
        let data_mod_value = data_mod(&root, "b", &["carcols.dat"], THIRD_LOAD_ORDER);
        profile.mods.push(data_mod_value);
        profile.extra.insert("winners".to_string(), winners.clone());
        write_profile_json(&root, &profile).fixture("write profile");

        let report = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
        assert!(
            !report.blockers.iter().any(|line| line.contains("winner")),
            "{winners}: the run copies every file, so nothing blocks it: {:?}",
            report.blockers
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}

/// The two winner maps the fixture judges: one narrow rule, one overlapping.
fn winner_case_tables() -> Vec<serde_json::Value>
{
    return vec![
        serde_json::json!({"data/*.cfg": "b"}),
        serde_json::json!({"data/*": "a", "*.cfg": "b"}),
    ];
}

/// A mod whose library source holds `files`, deployed to `data/`.
fn data_mod(root: &std::path::Path, id: &str, files: &[&str], load_order: i32) -> ProfileModEntry
{
    let state = state_directory(root);
    let source = state.join("library").join(id).join("source");
    fs::create_dir_all(source.join("payload")).fixture("create fixture");
    for file in files
    {
        fs::write(source.join("payload").join(file), id).fixture("write fixture");
    }
    let config_path = state.join("mods").join(id).join("mod.json");
    fs::create_dir_all(config_path.parent().fixture("config parent")).fixture("create fixture");
    fs::write(
        &config_path,
        format!(
            r#"{{"version":1,"id":"{id}","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"payload","target":"data","kind":"game","enabled":true,"optional":false}}]}}"#,
            source.display().to_string().replace('\\', "\\\\")
        ),
    )
    .fixture("write fixture");
    return ProfileModEntry {
        id: id.to_string(),
        enabled: true,
        load_order,
        config: config_path,
        root_overrides: std::collections::BTreeMap::new(),
    };
}


#[test]
fn an_enabled_mod_that_is_only_manual_steps_warns_that_it_installs_nothing()
{
    // SR2's No-IntroFix and ten GTA IV mods were approved and enabled with no
    // install root; preflight only said they "need manual steps", so every
    // profile silently got nothing from them.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-manual-only-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let state = state_directory(&root);
    let mut profile = ProfileJson {
        name: "p".to_string(),
        ..Default::default()
    };
    for (id, review, load_order) in an_enabled_mod_that_is_only_manual_steps_warns_that_it_installs_nothing_cases()
    {
        let source = state.join("library").join(id).join("source");
        fs::create_dir_all(source.join("videos")).fixture("create fixture");
        let config_path = state.join("mods").join(id).join("mod.json");
        fs::create_dir_all(config_path.parent().fixture("config parent"))
            .fixture("create fixture");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"{id}","package":"x","source_root":"{}","enabled":true,"shape":"mixed","review":"{review}","install_roots":[],"manual_payloads":[{{"path":"videos","tool":"manual placement","reason":"no install rule recognises this folder"}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        profile.mods.push(ProfileModEntry {
            id: id.to_string(),
            enabled: true,
            load_order,
            config: config_path,
            root_overrides: std::collections::BTreeMap::new(),
        });
    }
    write_profile_json(&root, &profile).fixture("write profile");

    let report = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
    let warning_for = |id: &str| {
        return report
            .warnings
            .iter()
            .find(|warning| warning.starts_with(&format!("{id} is enabled but installs nothing")))
            .cloned();
    };
    let approved = warning_for("approved_mod").fixture("an approved mod is called out");
    assert!(approved.contains("1 manual step(s)"), "{approved}");
    assert!(
        approved.contains("approval does not make it install anything"),
        "the approval is named: {approved}"
    );
    let auto = warning_for("auto_mod").fixture("an unapproved mod is called out too");
    assert!(!auto.contains("approval"), "{auto}");
    fs::remove_dir_all(&root).fixture("remove fixture");
}


/// Cases for `an_enabled_mod_that_is_only_manual_steps_warns_that_it_installs_nothing`, declared apart from the logic that reads them.
fn an_enabled_mod_that_is_only_manual_steps_warns_that_it_installs_nothing_cases() -> Vec<(&'static str, &'static str, i32)>
{
    return vec![ ("approved_mod", "approved", FIRST_LOAD_ORDER), ("auto_mod", "auto", SECOND_LOAD_ORDER),];
}

#[test]
fn a_modloader_mod_on_a_game_without_modloader_is_warned()
{
    // A ModLoader mod installs into `modloader/<folder>`, which only the
    // ModLoader ASI reads. On a game without it the run copied the files,
    // preflight passed without a word and the mod never loaded.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-no-modloader-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let source = state.join("library").join("car").join("source");
    fs::create_dir_all(source.join("payload")).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    fs::write(source.join("payload").join("infernus.dff"), b"car").fixture("write fixture");
    let config = state.join("mods").join("car").join("mod.json");
    fs::create_dir_all(config.parent().fixture("config parent")).fixture("create fixture");
    let mod_json = serde_json::json!({
        "version": 1, "id": "car", "package": "x", "source_root": source.display().to_string(),
        "enabled": true,
        "install_roots": [{"source": "payload", "target": "modloader/100_car", "kind": "modloader", "enabled": true, "optional": false}]
    });
    fs::write(&config, mod_json.to_string()).fixture("write fixture");
    let profile = ProfileJson {
        name: "p".to_string(),
        mods: vec![ProfileModEntry {
            id: "car".to_string(),
            enabled: true,
            load_order: FIRST_LOAD_ORDER,
            config,
            root_overrides: std::collections::BTreeMap::new(),
        }],
        ..Default::default()
    };
    write_profile_json(&root, &profile).fixture("write profile");
    let warns = |root: &std::path::Path| {
        let report = preflight_profile(root, "p", ForceMode::Unforced).fixture("preflight");
        return report.warnings.iter().any(|line| line.contains("ModLoader is not installed"));
    };

    assert!(warns(&root), "the missing loader is reported");
    fs::write(root.join("modloader.asi"), b"loader").fixture("install the loader");
    assert!(!warns(&root), "an installed loader is not reported");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_cleo_mod_on_a_game_without_cleo_is_warned()
{
    // A CLEO script runs only under the CLEO library. On a game without
    // CLEO.asi the run copied the scripts into CLEO/ and preflight passed.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-no-cleo-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let source = state.join("library").join("trainer").join("source");
    fs::create_dir_all(source.join("CLEO")).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    fs::write(source.join("CLEO").join("trainer.cs"), b"cs").fixture("write fixture");
    let config = state.join("mods").join("trainer").join("mod.json");
    fs::create_dir_all(config.parent().fixture("config parent")).fixture("create fixture");
    let mod_json = serde_json::json!({
        "version": 1, "id": "trainer", "package": "x", "source_root": source.display().to_string(),
        "enabled": true,
        "install_roots": [{"source": "CLEO", "target": "CLEO", "kind": "cleo", "enabled": true, "optional": false}]
    });
    fs::write(&config, mod_json.to_string()).fixture("write fixture");
    let profile = ProfileJson {
        name: "p".to_string(),
        mods: vec![ProfileModEntry {
            id: "trainer".to_string(),
            enabled: true,
            load_order: FIRST_LOAD_ORDER,
            config,
            root_overrides: std::collections::BTreeMap::new(),
        }],
        ..Default::default()
    };
    write_profile_json(&root, &profile).fixture("write profile");
    let warns = |root: &std::path::Path| {
        let report = preflight_profile(root, "p", ForceMode::Unforced).fixture("preflight");
        return report.warnings.iter().any(|line| line.contains("CLEO is not installed"));
    };

    assert!(warns(&root), "the missing CLEO library is reported");
    fs::write(root.join("CLEO.asi"), b"cleo").fixture("install CLEO");
    assert!(!warns(&root), "an installed CLEO library is not reported");
    fs::remove_dir_all(&root).fixture("remove fixture");
}



#[test]
fn a_runtime_the_profile_deploys_itself_is_not_reported_missing()
{
    // CLEO.asi is an ordinary ASI a run copies: a profile carrying the CLEO
    // library deploys it beside the scripts, so it is there while the game
    // runs, as GTA IV's loader check already counts a deployed loader.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-cleo-deployed-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let state = state_directory(&root);
    let mut mods = Vec::new();
    for (id, folder, file, target, kind) in a_runtime_the_profile_deploys_itself_is_not_reported_missing_cases()
    {
        let source = state.join("library").join(id).join("source");
        fs::create_dir_all(source.join(folder)).fixture("create fixture");
        fs::write(source.join(folder).join(file), id).fixture("write fixture");
        let config = state.join("mods").join(id).join("mod.json");
        fs::create_dir_all(config.parent().fixture("config parent")).fixture("create fixture");
        let mod_json = serde_json::json!({
            "version": 1, "id": id, "package": "x", "source_root": source.display().to_string(),
            "enabled": true,
            "install_roots": [{"source": folder, "target": target, "kind": kind, "enabled": true, "optional": false}]
        });
        fs::write(&config, mod_json.to_string()).fixture("write fixture");
        mods.push(ProfileModEntry {
            id: id.to_string(),
            enabled: true,
            load_order: FIRST_LOAD_ORDER,
            config,
            root_overrides: std::collections::BTreeMap::new(),
        });
    }
    let profile = ProfileJson {
        name: "p".to_string(),
        mods,
        ..Default::default()
    };
    write_profile_json(&root, &profile).fixture("write profile");

    let report = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");

    assert!(
        !report.warnings.iter().any(|line| line.contains("CLEO is not installed")),
        "the profile deploys CLEO.asi itself: {:?}",
        report.warnings
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}


/// Cases for `a_runtime_the_profile_deploys_itself_is_not_reported_missing`, declared apart from the logic that reads them.
fn a_runtime_the_profile_deploys_itself_is_not_reported_missing_cases() -> Vec<(&'static str, &'static str, &'static str, &'static str, &'static str)>
{
    return vec![ ("trainer", "CLEO", "trainer.cs", "CLEO", "cleo"), ("cleolib", "lib", "CLEO.asi", ".", "asi"),];
}