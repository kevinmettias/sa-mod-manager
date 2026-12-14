//! Tests for winner overrides that name a missing mod or match no file.

use super::*;

#[test]
fn winner_naming_a_missing_mod_warns_without_blocking_the_run()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-winner-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let mod_dir = state.join("mods").join("a");
    let profile_dir = state.join("profiles");
    fs::create_dir_all(&mod_dir).expect("create fixture");
    fs::create_dir_all(&profile_dir).expect("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let config_path = mod_dir.join("mod.json");
    fs::write(
        &config_path,
        r#"{"version":1,"id":"a","package":"a","install_roots":[]}"#,
    )
    .expect("write fixture");
    fs::write(
        profile_dir.join("w.json"),
        format!(
            r#"{{"version":1,"name":"w","game_root":"{}","mods":[{{"id":"a","enabled":true,"load_order":100,"config":"{}"}}],"winners":{{"modloader/a.dat":"missing"}}}}"#,
            root.display().to_string().replace('\\', "\\\\"),
            config_path.display().to_string().replace('\\', "\\\\")
        ),
    )
    .expect("write fixture");

    // A run lets a winner decide only among a file's providers, so a rule
    // naming a missing mod decides nothing: the file goes by load order.
    // That is worth a warning (a typo, a stale rule), not a blocked run.
    let report = preflight_profile(&root, "w", ForceMode::Unforced).expect("preflight runs");
    assert!(!report.is_blocked(), "{:?}", report.blockers);
    assert!(report
        .warnings
        .iter()
        .any(|line| line.contains("winner") && line.contains("missing")));
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// Load orders for the two fixture mods: the first loads before the second.
pub(super) const EARLIER_LOAD_ORDER: i32 = 100;

pub(super) const LATER_LOAD_ORDER: i32 = 200;

#[test]
fn a_winner_rule_that_matches_no_file_is_named()
{
    // `profile-winner p data/handling.cfg a` for two ModLoader mods was
    // accepted and decided nothing: their files land in
    // modloader/<folder>/data/handling.cfg, which the pattern does not
    // match. Preflight named only a rule whose mod lacked the files it
    // matched, never one that matched no file at all.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-idle-winner-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    fs::create_dir_all(state.join("profiles")).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let mut mods = Vec::new();
    for (id, order) in [("a", EARLIER_LOAD_ORDER), ("b", LATER_LOAD_ORDER)]
    {
        let source = state.join("library").join(id).join("source");
        fs::create_dir_all(source.join("data")).fixture("create fixture");
        fs::write(source.join("data").join("handling.cfg"), id).fixture("write fixture");
        let config = state.join("mods").join(id).join("mod.json");
        fs::create_dir_all(state.join("mods").join(id)).fixture("create fixture");
        let document = serde_json::json!({
            "version": 1, "id": id, "package": "x", "source_root": source.display().to_string(), "enabled": true,
            "install_roots": [{"source": ".", "target": format!("modloader/{id}"), "kind": "modloader", "enabled": true, "optional": false}]
        });
        fs::write(&config, document.to_string()).fixture("write fixture");
        mods.push(serde_json::json!({"id": id, "enabled": true, "load_order": order, "config": config.display().to_string()}));
    }
    let profile = serde_json::json!({
        "version": 1, "name": "p", "mods": mods,
        "winners": {"data/handling.cfg": "a"}
    });
    fs::write(state.join("profiles").join("p.json"), profile.to_string()).fixture("write fixture");

    let report = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");

    assert!(
        report.warnings.iter().any(|warning| warning.contains("matches no file") && warning.contains("modloader/a/data/handling.cfg")),
        "{:?}",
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
pub(super) fn winner_case_tables() -> Vec<serde_json::Value>
{
    return vec![
        serde_json::json!({"data/*.cfg": "b"}),
        serde_json::json!({"data/*": "a", "*.cfg": "b"}),
    ];
}

/// A mod whose library source holds `files`, deployed to `data/`.
pub(super) fn data_mod(root: &std::path::Path, id: &str, files: &[&str], load_order: i32) -> ProfileModEntry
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
