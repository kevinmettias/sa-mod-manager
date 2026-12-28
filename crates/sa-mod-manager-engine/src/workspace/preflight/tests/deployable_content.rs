//! Tests for manual-step notes and for an enabled mod that installs nothing.

use super::*;

#[test]
fn manual_step_warning_names_alternatives_and_option_steps()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-steps-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let mod_dir = state.join("mods").join("choices");
    let profiles = state.join("profiles");
    fs::create_dir_all(&mod_dir).expect("create fixture");
    fs::create_dir_all(&profiles).expect("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let config = serde_json::json!({
        "version": 1,
        "id": "choices",
        "package": "x",
        "shape": "root-asi",
        "review": "auto",
        "install_roots": [],
        "available_options": ["Traffic"],
        "manual_payloads": [
            {
                "path": "Traffic/A Version.oiv",
                "tool": "OpenIV",
                "reason": "",
                "choice_group": "traffic"
            },
            {
                "path": "Traffic/B Version.oiv",
                "tool": "OpenIV",
                "reason": "",
                "choice_group": "traffic"
            }
        ]
    });
    let config_path = mod_dir.join("mod.json");
    fs::write(&config_path, config.to_string()).expect("write fixture");
    let profile = serde_json::json!({
        "version": 1,
        "name": "choices",
        "game_root": root.display().to_string(),
        "mods": [{
            "id": "choices",
            "enabled": true,
            "load_order": SAMPLE_LOAD_ORDER,
            "config": config_path.display().to_string()
        }]
    });
    fs::write(profiles.join("choices.json"), profile.to_string()).expect("write fixture");

    let report = preflight_profile(&root, "choices", ForceMode::Unforced).expect("preflight runs");
    let warning = report
        .warnings
        .iter()
        .find(|warning| warning.contains("to do by hand with"))
        .expect("steps to do by hand are warned about");
    assert!(warning.contains("alternative installers"), "{warning}");
    assert!(warning.contains("option-folder steps"), "{warning}");
    fs::remove_dir_all(&root).expect("remove fixture");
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
pub(super) fn an_enabled_mod_that_is_only_manual_steps_warns_that_it_installs_nothing_cases() -> Vec<(&'static str, &'static str, i32)>
{
    return vec![ ("approved_mod", "approved", FIRST_LOAD_ORDER), ("auto_mod", "auto", SECOND_LOAD_ORDER),];
}
