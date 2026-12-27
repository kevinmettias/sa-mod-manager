//! Tests for the review gate and for requirements and conflicts among the mods a run deploys.

use super::*;

#[test]
fn review_gating_names_only_unapproved_risky_shapes()
{
    assert!(has_review_requirement("direct-game-tree"));
    assert!(has_review_requirement("img-pack"));
    assert!(has_review_requirement("installer-payload"));
    assert!(!has_review_requirement("root-asi"));
    assert!(!has_review_requirement("cleo-package"));
}

#[test]
fn risky_shape_blocks_and_force_records_an_override()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let mod_dir = state.join("mods").join("risky");
    let profile_dir = state.join("profiles");
    fs::create_dir_all(&mod_dir).expect("create fixture");
    fs::create_dir_all(&profile_dir).expect("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let config_path = mod_dir.join("mod.json");
    fs::write(
        &config_path,
        r#"{"version":1,"id":"risky","package":"x","shape":"direct-game-tree","review":"needs-review","install_roots":[]}"#,
    )
    .expect("write fixture");
    fs::write(
        profile_dir.join("risky.json"),
        format!(
            r#"{{"version":1,"name":"risky","game_root":"{}","mods":[{{"id":"risky","enabled":true,"load_order":100,"config":"{}"}}]}}"#,
            root.display().to_string().replace('\\', "\\\\"),
            config_path.display().to_string().replace('\\', "\\\\")
        ),
    )
    .expect("write fixture");

    let blocked = preflight_profile(&root, "risky", ForceMode::Unforced).expect("preflight runs");
    assert!(blocked.is_blocked());
    assert_eq!(blocked.blockers.len(), 1);

    let forced = preflight_profile(&root, "risky", ForceMode::Forced).expect("preflight runs");
    assert!(!forced.is_blocked());
    assert_eq!(forced.overrides.len(), 1);
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn conflicting_mods_are_reported_before_a_run()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-conflict-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let profiles = state.join("profiles");
    fs::create_dir_all(&profiles).expect("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let mut configs = Vec::new();
    for id in conflicting_mods_are_reported_before_a_run_cases()
    {
        let source = state.join("library").join(id).join("source");
        fs::create_dir_all(source.join("files")).expect("create fixture");
        fs::write(source.join("files").join("same.cs"), id.as_bytes()).expect("write fixture");
        let config_dir = state.join("mods").join(id);
        fs::create_dir_all(&config_dir).expect("create fixture");
        let config_path = config_dir.join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"{id}","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"files","target":"CLEO","kind":"cleo","enabled":true,"optional":false}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
        configs.push(config_path);
    }
    let [config_a, config_b] = configs.as_slice() else
    {
        panic!("expected the two mod configs, got {configs:?}");
    };
    fs::write(
        profiles.join("p.json"),
        format!(
            r#"{{"version":1,"name":"p","mods":[{{"id":"a","enabled":true,"load_order":100,"config":"{}"}},{{"id":"b","enabled":true,"load_order":200,"config":"{}"}}]}}"#,
            config_a.display().to_string().replace('\\', "\\\\"),
            config_b.display().to_string().replace('\\', "\\\\")
        ),
    )
    .expect("write fixture");

    let outcome = preflight_profile(&root, "p", ForceMode::Unforced).expect("preflight runs");
    assert!(outcome
        .warnings
        .iter()
        .any(|line| line.contains("shared by more than one mod") && line.contains("same.cs")));
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// Cases for `conflicting_mods_are_reported_before_a_run`, declared apart from the logic that reads them.
pub(super) fn conflicting_mods_are_reported_before_a_run_cases() -> Vec<&'static str>
{
    return vec!["a", "b"];
}

/// The mods the fixture writes: id, enabled flag and its `requires` JSON.
pub(super) const SAMPLE_REQUIREMENT_CASES: [(&str, bool, &str); 2] =
    [("a", true, r#"["b"]"#), ("b", false, "[]")];

#[test]
fn preflight_reasons_about_the_mods_the_run_actually_deploys()
{
    // The run skips a mod whose own mod.json is disabled. Preflight and
    // the conflict index counted it anyway: it satisfied another mod's
    // `requires` (that mod then ran without its dependency) and was
    // reported as sharing a file it never copies.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-deployed-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let profiles = state.join("profiles");
    fs::create_dir_all(&profiles).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let mut configs = Vec::new();
    for (id, enabled, requires) in SAMPLE_REQUIREMENT_CASES
    {
        let source = state.join("library").join(id).join("source");
        fs::create_dir_all(source.join("files")).fixture("create fixture");
        fs::write(source.join("files").join("same.cs"), id.as_bytes()).fixture("write fixture");
        let config_path = state.join("mods").join(id).join("mod.json");
        fs::create_dir_all(config_path.parent().fixture("parent")).fixture("create fixture");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"{id}","package":"x","source_root":"{}","enabled":{enabled},"requires":{requires},"install_roots":[{{"source":"files","target":"CLEO","kind":"cleo","enabled":true,"optional":false}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        configs.push(config_path);
    }
    let [config_a, config_b] = configs.as_slice() else
    {
        panic!("expected the two mod configs, got {configs:?}");
    };
    fs::write(
        profiles.join("p.json"),
        format!(
            r#"{{"version":1,"name":"p","mods":[{{"id":"a","enabled":true,"load_order":100,"config":"{}"}},{{"id":"b","enabled":true,"load_order":200,"config":"{}"}}]}}"#,
            config_a.display().to_string().replace('\\', "\\\\"),
            config_b.display().to_string().replace('\\', "\\\\")
        ),
    )
    .fixture("write fixture");

    let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight runs");
    assert!(
        outcome.blockers.iter().any(|line| line.contains("a requires `b`")),
        "b never deploys, so a's requirement is unmet: {:?}",
        outcome.blockers
    );
    assert!(
        !outcome.warnings.iter().any(|line| line.contains("shared by more than one mod")),
        "only a copies same.cs: {:?}",
        outcome.warnings
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// The mods the fixture writes: id, requires JSON and conflicts JSON.
pub(super) const SAMPLE_CONFLICT_CASES: [(&str, &str, &str); 3] = [
    ("proper_fixes_for_rosa_evolved", r#"["rosa_evolved"]"#, r#"["proper_fixes"]"#),
    ("a", r#"["=b"]"#, "[]"),
    ("b", "[]", "[]"),
];

#[test]
fn a_mods_requires_and_conflicts_never_match_the_mod_itself()
{
    // `requires`/`conflicts` tokens matched every enabled id by substring,
    // the mod's own included, and had no `=exact` form: a mod requiring
    // `rosa_evolved` satisfied itself (its real dependency went unchecked)
    // and one declaring `conflicts: ["proper_fixes"]` blocked against
    // itself, while `=b` (the documented exact form) never matched `b`.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-self-match-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    fs::create_dir_all(state.join("profiles")).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let mut mods = Vec::new();
    for (id, requires, conflicts) in SAMPLE_CONFLICT_CASES
    {
        let config = state.join("mods").join(id).join("mod.json");
        fs::create_dir_all(config.parent().fixture("parent")).fixture("create fixture");
        fs::write(
            &config,
            format!(
                r#"{{"version":1,"id":"{id}","package":"x","install_roots":[],"requires":{requires},"conflicts":{conflicts}}}"#
            ),
        )
        .fixture("write fixture");
        mods.push(format!(
            r#"{{"id":"{id}","enabled":true,"load_order":100,"config":"{}"}}"#,
            config.display().to_string().replace('\\', "\\\\")
        ));
    }
    fs::write(
        state.join("profiles").join("s.json"),
        format!(r#"{{"version":1,"name":"s","mods":[{}]}}"#, mods.join(",")),
    )
    .fixture("write profile");

    let report = preflight_profile(&root, "s", ForceMode::Unforced).fixture("preflight runs");
    assert!(
        report
            .blockers
            .iter()
            .any(|line| line.contains("requires `rosa_evolved`")),
        "the real dependency is checked: {:?}",
        report.blockers
    );
    assert!(
        !report.blockers.iter().any(|line| line.contains("conflicts with")),
        "a mod does not conflict with itself: {:?}",
        report.blockers
    );
    assert!(
        !report.blockers.iter().any(|line| line.starts_with("a requires")),
        "`=b` is satisfied by the enabled mod b: {:?}",
        report.blockers
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}
