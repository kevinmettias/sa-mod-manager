//! Tests for compatibility catalog rule matching, findings and fixes.

use super::*;
use crate::prelude::FixtureValue;

#[test]
fn sa_rules_are_not_applied_to_other_adapters()
{
    let write_profile_fixture = |root: &Path| {
        let profiles = state_directory(root).join("profiles");
        fs::create_dir_all(&profiles).expect("create fixture");
        fs::write(
            profiles.join("p.json"),
            r#"{"version":1,"name":"p","mods":[{"id":"storyline_improvement","enabled":true,"load_order":100,"config":"x"},{"id":"proper_fixes_for_rosa_evolved","enabled":true,"load_order":110,"config":"y"}]}"#,
        )
        .expect("write fixture");
    };

    let iv_root = env::temp_dir().join(format!(
        "sa-mod-manager-compat-iv-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&iv_root).expect("create fixture");
    fs::write(iv_root.join("GTAIV.exe"), b"exe").expect("write fixture");
    write_profile_fixture(&iv_root);
    assert!(check_profile_compat(&iv_root, "p")
        .expect("check")
        .is_empty());
    fs::remove_dir_all(&iv_root).expect("remove fixture");

    // An unresolved root applies no game-specific catalog.
    let unknown_root = env::temp_dir().join(format!(
        "sa-mod-manager-compat-unknown-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&unknown_root).expect("create fixture");
    write_profile_fixture(&unknown_root);
    assert!(check_profile_compat(&unknown_root, "p")
        .expect("check")
        .is_empty());
    fs::remove_dir_all(&unknown_root).expect("remove fixture");
}

#[test]
fn ignore_file_rule_fires_and_fix_writes_profile_list()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-compat-fix-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    fs::create_dir_all(&root).fixture("create game");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
    let rosa_source = state
        .join("library")
        .join("rosa_evolved_june")
        .join("source");
    fs::create_dir_all(&rosa_source).fixture("create fixture");
    fs::write(rosa_source.join("weapon.dat"), b"weapon").fixture("write fixture");
    let profiles = state.join("profiles");
    fs::create_dir_all(&profiles).fixture("create fixture");
    let profile = serde_json::json!({
        "version": 1,
        "name": "p",
        "mods": [
            {"id": "immersive_weapons_pack-1", "enabled": true, "load_order": SAMPLE_LOAD_ORDER, "config": "immersive/mod.json"},
            {"id": "rosa_evolved_june", "enabled": true, "load_order": SAMPLE_SECOND_LOAD_ORDER, "config": "rosa/mod.json"}
        ]
    });
    fs::write(
        profiles.join("p.json"),
        serde_json::to_string(&profile).fixture("serialize"),
    )
    .fixture("write fixture");

    let findings = check_profile_compat(&root, "p").fixture("check");
    let finding = findings
        .iter()
        .find(|finding| finding.rule == "immersive-weapons-rosa-weapon-dat")
        .fixture("the file-ignore rule fires");
    assert!(
        finding
            .evidence
            .iter()
            .any(|line| line == "enabled: immersive_weapons_pack-1, rosa_evolved_june"),
        "the finding names the matched mods: {:?}",
        finding.evidence
    );

    let fixed = apply_compat_fixes(&root, "p").fixture("fix");
    assert_eq!(fixed.len(), 1);
    let after = read_profile_json(&profiles.join("p.json")).fixture("read profile");
    let ignored = after
        .extra
        .get("ignore_files")
        .and_then(serde_json::Value::as_array)
        .fixture("ignore_files array");
    assert!(ignored.iter().any(|value| value.as_str() == Some("weapon.dat")));
    assert!(check_profile_compat(&root, "p")
        .fixture("recheck")
        .iter()
        .all(|finding| finding.rule != "immersive-weapons-rosa-weapon-dat"));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_catalog_rule_fires_only_for_the_game_it_is_scoped_to()
{
    // A rule's `adapter` scoped it nowhere: on San Andreas every rule
    // fired, a GTA IV one included, and on any other game none did, so a
    // user catalog could not warn about GTA IV, V or Saints Row mods.
    let rules: Vec<super::super::super::rules::CompatRule> = serde_json::from_value(serde_json::json!([
        {"id": "any", "kind": "warning", "when": ["alpha"], "severity": "warning", "message": "m"},
        {"id": "iv", "kind": "warning", "adapter": "gta-iv", "when": ["alpha"], "severity": "warning", "message": "m"},
        {"id": "v", "kind": "warning", "adapter": "gta-v", "when": ["alpha"], "severity": "warning", "message": "m"}
    ]))
    .fixture("rules");
    let fired = |executable: Option<&str>| {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-compat-scope-{}-{}-{}",
            executable.unwrap_or("none"),
            std::process::id(),
            unix_now()
        ));
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).fixture("create fixture");
        if let Some(executable) = executable
        {
            fs::write(root.join(executable), b"exe").fixture("write fixture");
        }
        fs::write(
            profiles.join("p.json"),
            r#"{"version":1,"name":"p","mods":[{"id":"alpha","enabled":true,"load_order":100,"config":"alpha/mod.json"}]}"#,
        )
        .fixture("write fixture");
        let mut ids: Vec<String> = check_profile_compat_with(&root, "p", rules.clone())
            .fixture("check")
            .into_iter()
            .map(|finding| finding.rule)
            .collect();
        ids.sort();
        fs::remove_dir_all(&root).fixture("remove fixture");
        return ids;
    };

    assert!(
        fired(None).is_empty(),
        "an unresolved root applies no game-specific catalog"
    );
    assert_eq!(
        fired(Some("gta_sa.exe")),
        vec!["any"],
        "a rule that names no game is about every game"
    );
    assert_eq!(fired(Some("GTAIV.exe")), vec!["any", "iv"]);
}

#[test]
fn an_installed_dependency_satisfies_a_requires_rule_in_any_case()
{
    // Rule tokens match mod ids without regard to case, but the installed
    // dependency's id was compared exactly: `requires: PedFuncs` reported
    // PedFuncs missing with PedFuncs.asi in the game folder.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-compat-requires-case-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let profiles = state_directory(&root).join("profiles");
    fs::create_dir_all(&profiles).fixture("create fixture");
    fs::write(root.join("PedFuncs.asi"), b"asi").fixture("write fixture");
    fs::write(
        profiles.join("p.json"),
        r#"{"version":1,"name":"p","mods":[{"id":"alpha","enabled":true,"load_order":100,"config":"alpha/mod.json"}]}"#,
    )
    .fixture("write fixture");
    let rules: Vec<super::super::super::rules::CompatRule> = serde_json::from_value(serde_json::json!([
        {"id": "needs-pedfuncs", "kind": "requires", "when": ["alpha"], "requires": "PedFuncs", "severity": "warning", "message": "m"}
    ]))
    .fixture("rules");

    let findings = check_profile_compat_with(&root, "p", rules).fixture("check");

    assert!(findings.is_empty(), "{findings:?}");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn only_an_ignore_entry_the_profile_uses_clears_an_ignore_file_rule()
{
    // Any mention of the file anywhere in modloader.ini (a comment, a
    // longer file name, another profile's IgnoreFiles) counted as ignored,
    // so the finding vanished while ModLoader still loaded both copies.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-compat-ini-ignore-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    fs::create_dir_all(&root).fixture("create game");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
    let rosa_source = state.join("library").join("rosa_evolved_june").join("source");
    fs::create_dir_all(&rosa_source).fixture("create fixture");
    fs::write(rosa_source.join("weapon.dat"), b"weapon").fixture("write fixture");
    fs::create_dir_all(state.join("profiles")).fixture("create fixture");
    fs::write(
        state.join("profiles").join("p.json"),
        serde_json::to_string(&serde_json::json!({
            "version": 1,
            "name": "p",
            "mods": [
                {"id": "immersive_weapons_pack-1", "enabled": true, "load_order": SAMPLE_LOAD_ORDER, "config": "immersive/mod.json"},
                {"id": "rosa_evolved_june", "enabled": true, "load_order": SAMPLE_SECOND_LOAD_ORDER, "config": "rosa/mod.json"}
            ]
        }))
        .fixture("serialize"),
    )
    .fixture("write fixture");
    fs::create_dir_all(root.join("modloader")).fixture("create fixture");
    let ini = root.join("modloader").join("modloader.ini");
    let fires = || {
        check_profile_compat(&root, "p")
            .fixture("check")
            .iter()
            .any(|finding| finding.rule == "immersive-weapons-rosa-weapon-dat")
    };
    let unrelated = "[Folder.Config]\nProfile = Mine\n\n\
                         [Profiles.Mine.Priority]\n; weapon.dat ships twice\n\
                         rosa = 60\n\n[Profiles.Mine.IgnoreFiles]\nold_weapon.dat\n\n\
                         [Profiles.Other.IgnoreFiles]\nweapon.dat\n";
    fs::write(&ini, unrelated).fixture("write ini");
    assert!(fires(), "no entry the profile uses ignores weapon.dat");

    // The managed profile inherits the active one; a glob counts too.
    fs::write(&ini, format!("{unrelated}\n[Profiles.Mine.IgnoreFiles]\nWEAPON.DAT\n"))
        .fixture("write ini");
    assert!(!fires(), "the inherited active profile ignores it");
    fs::write(&ini, format!("{unrelated}\n[Profiles.SAMM_p.IgnoreFiles]\n*.dat\n"))
        .fixture("write ini");
    assert!(!fires(), "the managed profile's glob ignores it");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_rule_is_about_distinct_mods_and_unless_means_another_mod()
{
    // `when: [A, B]` was satisfied by one mod matching both tokens, and
    // the mods a rule is about counted toward its `unless`. The bundled
    // `proper-fixes-rosa-without-rosa` (unless `rosa_evolved`) could then
    // never fire, since the Proper Fixes variant's own id contains it, and
    // `priority-proper-fixes-above-rosa` matched Proper Fixes alone.
    let rule = |when: &[&str], unless: &[&str]| -> super::super::super::rules::CompatRule {
        return serde_json::from_value(serde_json::json!({
            "id": "t", "kind": "warning", "when": when, "unless": unless,
            "severity": "warning", "message": "m"
        }))
        .fixture("rule");
    };
    let ids = |values: &[&str]| -> BTreeSet<String> {
        return values.iter().map(|value| value.to_string()).collect();
    };
    let without_rosa = rule(&["proper_fixes_for_rosa_evolved"], &["rosa_evolved"]);
    assert!(
        is_rule_match(&without_rosa, &ids(&["proper_fixes_for_rosa_evolved"])),
        "the variant alone fires: its own id does not count as RoSA"
    );
    assert!(
        !is_rule_match(
            &without_rosa,
            &ids(&["proper_fixes_for_rosa_evolved", "rosa_evolved_june"])
        ),
        "another mod matching `unless` suppresses it"
    );
    let pair = rule(&["proper_fixes_for_rosa_evolved", "rosa_evolved"], &[]);
    assert!(
        !is_rule_match(&pair, &ids(&["proper_fixes_for_rosa_evolved"])),
        "one mod is not the pair the rule is about"
    );
    assert!(is_rule_match(
        &pair,
        &ids(&["proper_fixes_for_rosa_evolved", "rosa_evolved_june"])
    ));
}

#[test]
fn exact_rule_tokens_distinguish_a_mod_from_its_variant()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-compat-exact-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    fs::create_dir_all(&root).fixture("create game");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
    let profiles = state.join("profiles");
    fs::create_dir_all(&profiles).fixture("create fixture");
    let write_profile = |ids: &[&str]| {
        let mods: Vec<serde_json::Value> = ids
            .iter()
            .map(|id| {
                serde_json::json!({
                    "id": id,
                    "enabled": true,
                    "load_order": SAMPLE_LOAD_ORDER,
                    "config": format!("{id}/mod.json"),
                })
            })
            .collect();
        let profile = serde_json::json!({
            "version": 1,
            "name": "p",
            "mods": mods
        });
        fs::write(
            profiles.join("p.json"),
            serde_json::to_string(&profile).fixture("serialize"),
        )
        .fixture("write fixture");
    };
    let rule = |ids: &[&str]| -> bool {
        write_profile(ids);
        check_profile_compat(&root, "p")
            .fixture("check")
            .iter()
            .any(|finding| finding.rule == "proper-fixes-standard-and-rosa-variant")
    };

    assert!(
        rule(&["proper_fixes", "proper_fixes_for_rosa_evolved"]),
        "both variants are redundant"
    );
    assert!(!rule(&["proper_fixes"]), "the standard pack alone is fine");
    assert!(
        !rule(&["proper_fixes_for_rosa_evolved"]),
        "the RoSA variant alone must not satisfy the `=proper_fixes` token"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_rule_requiring_an_exact_dependency_id_finds_it_installed()
{
    // `=` marks a required id as exact. Preflight strips it before
    // looking the id up in the dependency catalog; a compatibility rule
    // did not, so `requires: "=pedfuncs"` reported PedFuncs missing with
    // PedFuncs.asi installed.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-requires-exact-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
    fs::write(root.join("PedFuncs.asi"), b"asi").fixture("install PedFuncs");
    let rule: super::super::super::rules::CompatRule = serde_json::from_value(serde_json::json!({
        "id": "needs-pedfuncs",
        "kind": "requires",
        "requires": "=pedfuncs",
        "severity": "error",
        "message": "needs PedFuncs",
    }))
    .fixture("rule");

    let finding = requires_finding(&root, &rule, &BTreeSet::new());

    assert!(finding.is_none(), "PedFuncs is installed: {finding:?}");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// The bundled rule that orders Proper Fixes above RoSA Evolved.
const PROPER_FIXES_RULE: &str = "priority-proper-fixes-above-rosa";
/// Priorities the user pinned the other way round.
const PINNED_LOW: i32 = 10;
const PINNED_HIGH: i32 = 90;


#[test]
fn a_priority_fix_moves_the_folders_the_rule_found()
{
    // A `priority_above` rule finds its folders by a fragment of their
    // name (`proper fixes`). Its fix pinned priorities under the fragment
    // itself, which names no folder, so a run never applied them:
    // `doctor --fix` reported the order fixed and nothing changed.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-priority-fix-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("create game");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
    ensure_state(&root).fixture("create state");
    for (id, folder) in a_priority_fix_moves_the_folders_the_rule_found_cases()
    {
        let source = root.join("sources").join(id);
        fs::create_dir_all(&source).fixture("create source");
        fs::write(source.join("fix.dff"), b"dff").fixture("write payload");
        let config = state_directory(&root).join("mods").join(id).join("mod.json");
        fs::create_dir_all(config.parent().fixture("mod folder")).fixture("create mod folder");
        let mod_json = serde_json::json!({
            "version": 1,
            "id": id,
            "package": "x",
            "source_root": source.display().to_string(),
            "enabled": true,
            "install_roots": [{"source": ".", "target": format!("modloader/{folder}"), "kind": "modloader", "enabled": true, "optional": false}]
        });
        fs::write(&config, mod_json.to_string()).fixture("write mod.json");
        add_mod_to_profile_json(&root, "default", &config).fixture("add the mod");
    }
    // The run orders the pair by the rule; priorities pinned by hand win.
    let state = state_directory(&root);
    let mut overrides = super::super::super::modloader_priority::read_modloader_overrides(&state, "default");
    super::super::super::modloader_priority::set_folder_priority(&mut overrides, "1 Proper Fixes", Some(PINNED_LOW));
    super::super::super::modloader_priority::set_folder_priority(&mut overrides, "RoSA Project Evolved v2", Some(PINNED_HIGH));
    super::super::super::modloader_priority::write_modloader_overrides(&state, "default", &overrides)
        .fixture("pin the priorities");
    let is_violated = || {
        return check_profile_compat(&root, "default")
            .fixture("check the profile")
            .iter()
            .any(|finding| finding.rule == PROPER_FIXES_RULE);
    };
    assert!(is_violated(), "RoSA starts above Proper Fixes");

    apply_compat_fixes(&root, "default").fixture("apply the fixes");

    assert!(!is_violated(), "the fix puts Proper Fixes above RoSA");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// Cases for `a_priority_fix_moves_the_folders_the_rule_found`, declared apart from the logic that reads them.
fn a_priority_fix_moves_the_folders_the_rule_found_cases() -> Vec<(&'static str, &'static str)>
{
    return vec![("proper_fixes_for_rosa_evolved", "1 Proper Fixes"), ("rosa_evolved", "RoSA Project Evolved v2")];
}

#[test]
fn a_rule_without_a_game_is_about_the_game_of_the_package_that_brings_it()
{
    let game = crate::test_support::MadeUpGame::with_crate_loader("package-rule");
    game.add_mod("alpha", "a.txt", "crates/alpha");
    game.add_mod("zulu", "z.txt", "crates/zulu");
    assert!(crate::workspace::has_compat_rules(game.root()));
    let findings = check_profile_compat(game.root(), "default").fixture("check the profile");
    assert!(findings.iter().any(|finding| return finding.rule == "alpha-above-zulu"), "{findings:?}");

    let fixed = apply_compat_fixes(game.root(), "default").fixture("apply the fixes");

    assert_eq!(fixed.len(), 1, "{fixed:?}");
    let state = state_directory(game.root());
    let pinned = super::super::super::modloader_priority::read_modloader_overrides(&state, "default");
    let expected = BTreeMap::from([("alpha".to_string(), 40), ("zulu".to_string(), 1)]);
    assert_eq!(pinned, expected, "the highest priority is the one the game's loader allows");

    let shipped = crate::test_support::LoaderGame::installed("package-rule-other-game");
    let scopes: Vec<Option<String>> = super::super::super::rules::compat_rules()
        .into_iter()
        .filter(|rule| return rule.id == "alpha-above-zulu")
        .map(|rule| return rule.adapter)
        .collect();
    assert_eq!(scopes, vec![Some("crate-game".to_string())]);
    let context = crate::game::GameContext::resolve(shipped.root());
    assert!(!crate::game::is_compat_rule_applicable(&context, Some("crate-game")));
}

#[test]
fn a_folder_of_no_known_game_has_no_rules_and_no_fixes()
{
    let folder = crate::test_support::test_fixture_root("no-game-no-rules");
    assert!(!crate::workspace::has_compat_rules(&folder));
    assert!(!crate::workspace::offers_safe_fixes(&folder));
    crate::test_support::remove_fixture_tree(&folder);
}
