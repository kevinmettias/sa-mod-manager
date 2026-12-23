//! Tests for profile file conflicts: winners, per-mod summaries, pair preference, asset families and shadowed mods.

use super::*;

#[test]
fn winner_overrides_decide_the_reported_winner()
{
    let providers = vec!["earlier".to_string(), "later".to_string()];
    assert_eq!(
        pick_effective_winner(&providers, &[]).as_deref(),
        Some("later")
    );
    assert_eq!(
        pick_effective_winner(&providers, &["earlier".to_string()]).as_deref(),
        Some("earlier")
    );
    // Provider spelling wins over the override's casing.
    assert_eq!(
        pick_effective_winner(&providers, &["EARLIER".to_string()]).as_deref(),
        Some("earlier")
    );
    // A claim by a mod that does not provide the target decides nothing,
    // as in a run: load order picks the winner.
    assert_eq!(
        pick_effective_winner(&providers, &["missing".to_string()]).as_deref(),
        Some("later")
    );
    assert_eq!(
        pick_effective_winner(&providers, &["missing".to_string(), "earlier".to_string()])
            .as_deref(),
        Some("earlier"),
        "only the providing claim counts"
    );
    // Two providers claimed by disagreeing patterns suppress each other.
    assert_eq!(
        pick_effective_winner(
            &providers,
            &["earlier".to_string(), "later".to_string()]
        ),
        None
    );
}

#[test]
fn conflict_summary_counts_wins_and_losses_per_mod()
{
    let conflict = |winner: &str, providers: &[&str]| ProfileConflict {
        target: "modloader/shared/settings.ini".to_string(),
        providers: providers.iter().map(|id| id.to_string()).collect(),
        winner: winner.to_string(),
        winner_override: None,
        protected: None,
        documentation: false,
        mergeable: false,
    };
    let overridden = |winner: &str, providers: &[&str]| ProfileConflict {
        winner_override: Some(winner.to_string()),
        ..conflict(winner, providers)
    };
    let summary = summarize_conflicts(&[
        conflict("a", &["a", "b"]),
        conflict("a", &["b", "a"]),
        conflict("", &["a", "b"]),
    ]);

    assert_eq!(summary.len(), SAMPLE_FILE_COUNT);
    // The mod that only loses sorts first: it is the ordering candidate.
    let loser = summary.first().fixture("the losing mod's summary");
    assert_eq!(loser.mod_id, "b");
    assert_eq!(loser.wins, 0);
    assert_eq!(loser.losses, SAMPLE_FILE_COUNT);
    assert_eq!(loser.undecided, 1);
    let winner = summary.get(1).fixture("the winning mod's summary");
    assert_eq!(winner.mod_id, "a");
    assert_eq!(winner.wins, SAMPLE_FILE_COUNT);
    assert_eq!(winner.losses, 0);
    assert_eq!(winner.undecided, 1);

    let pairs = summarize_conflict_pairs(&[
        conflict("a", &["a", "b"]),
        conflict("a", &["b", "a"]),
        conflict("c", &["a", "b", "c"]),
        conflict("", &["a", "b"]),
    ]);
    assert_eq!(pairs.len(), SAMPLE_PAIR_COUNT);
    let larger = pairs.first().fixture("the pair with more files");
    assert_eq!(larger.winner, "a");
    assert_eq!(larger.loser, "b");
    assert_eq!(larger.files, SAMPLE_FILE_COUNT);
    let smaller = pairs.get(1).fixture("the pair with one file");
    assert_eq!(smaller.winner, "c");
    assert_eq!(smaller.loser, "a");
    assert_eq!(smaller.files, 1);

    // A target fixed by a `winners` override cannot be flipped by order, so
    // it is not counted in a pair; it still counts in the mod wins/losses.
    let pairs = summarize_conflict_pairs(&[
        conflict("a", &["a", "b"]),
        conflict("a", &["b", "a"]),
        overridden("b", &["a", "b"]),
    ]);
    assert_eq!(pairs.len(), 1);
    assert_eq!(pairs.first().fixture("one orderable pair").files, SAMPLE_FILE_COUNT);
    let summary = summarize_conflicts(&[overridden("b", &["a", "b"])]);
    let loser = summary.first().fixture("the overridden loser's summary");
    assert_eq!(loser.mod_id, "a");
    assert_eq!(loser.losses, 1);
    let winner = summary.get(1).fixture("the override winner's summary");
    assert_eq!(winner.mod_id, "b");
    assert_eq!(winner.wins, 1);
}

#[test]
fn step_summary_reports_decided_and_suggested_counts()
{
    let report = StepSuggestionReport {
        profile: "p".to_string(),
        shared: SAMPLE_SHARED,
        undecided: SAMPLE_UNDECIDED,
        suggestions: vec![
            StepSuggestion {
                target: "update/update.rpf::one".to_string(),
                providers: vec!["a".to_string(), "b".to_string()],
                suggested: "b".to_string(),
            },
            StepSuggestion {
                target: "update/update.rpf::two".to_string(),
                providers: vec!["a".to_string(), "b".to_string()],
                suggested: "b".to_string(),
            },
            StepSuggestion {
                target: "update/update.rpf::three".to_string(),
                providers: vec!["c".to_string(), "d".to_string()],
                suggested: "c".to_string(),
            },
        ],
    };
    let summary = summarize_step_suggestions(&report);
    assert_eq!(summary.shared, SAMPLE_SHARED);
    assert_eq!(summary.decided, 1);
    assert_eq!(summary.undecided, SAMPLE_UNDECIDED);
    assert_eq!(summary.suggested_providers.len(), SAMPLE_FILE_COUNT);
    let most = summary.suggested_providers.first().fixture("the most suggested provider");
    assert_eq!(most.mod_id, "b");
    assert_eq!(most.targets, SAMPLE_FILE_COUNT);
    let next = summary.suggested_providers.get(1).fixture("the next suggested provider");
    assert_eq!(next.mod_id, "c");
    assert_eq!(next.targets, 1);
}

#[test]
fn preferring_a_pair_moves_the_loser_after_the_winner()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-prefer-pair-{}-{}",
        std::process::id(),
        unix_now()
    ));
    ensure_state(&root).fixture("create fixture");
    let profiles = state_directory(&root).join("profiles");
    fs::create_dir_all(&profiles).fixture("create profiles");
    let profile = serde_json::json!({
        "version": 1,
        "name": "p",
        "mods": [
            {"id": "b", "enabled": true, "load_order": 0, "config": "b.json"},
            {"id": "a", "enabled": true, "load_order": 1, "config": "a.json"},
        ]
    });
    let profile_path = profiles.join("p.json");
    fs::write(
        &profile_path,
        serde_json::to_string_pretty(&profile).fixture("serialize profile"),
    )
    .fixture("write profile");

    // a currently wins; preferring b moves b after a.
    let preference = prefer_conflict_copy(&root, "p", "a", "b").fixture("prefer the losing copy");
    assert_eq!(preference, ConflictPreference::Moved, "b changed hands");
    let written: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&profile_path).fixture("read profile"))
            .fixture("parse profile");
    let mods = written.get("mods").and_then(serde_json::Value::as_array).fixture("mods");
    let a_order = mods
        .iter()
        .find(|entry| entry["id"] == "a")
        .fixture("a entry")["load_order"]
        .as_i64()
        .fixture("a order");
    let b_order = mods
        .iter()
        .find(|entry| entry["id"] == "b")
        .fixture("b entry")["load_order"]
        .as_i64()
        .fixture("b order");
    assert!(b_order > a_order, "b must load after a: {written}");
    let rules = written
        .get("load_order_rules")
        .and_then(serde_json::Value::as_array)
        .fixture("rules");
    assert!(
        rules
            .iter()
            .any(|rule| rule["before"] == "a" && rule["after"] == "b"),
        "the preference is stored as a profile rule: {written}"
    );

    let missing = prefer_conflict_copy(&root, "p", "a", "absent")
        .expect_err("unknown loser refused")
        .to_string();
    assert!(missing.contains("absent"));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_pair_is_preferred_whatever_case_its_ids_are_typed_in()
{
    // Every other command takes `ZZONE` for the mod `zzone`; this one
    // compared ids exactly and refused with "profile has no mod `ZZTWO`".
    // The rule it stores names the profile's own ids, as a solve matches.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-prefer-pair-case-{}-{}",
        std::process::id(),
        unix_now()
    ));
    ensure_state(&root).fixture("create fixture");
    let profiles = state_directory(&root).join("profiles");
    fs::create_dir_all(&profiles).fixture("create profiles");
    let profile = serde_json::json!({
        "version": 1,
        "name": "p",
        "mods": [
            {"id": "bb", "enabled": true, "load_order": 0, "config": "bb.json"},
            {"id": "aa", "enabled": true, "load_order": 1, "config": "aa.json"},
        ]
    });
    let profile_path = profiles.join("p.json");
    fs::write(&profile_path, profile.to_string()).fixture("write profile");

    prefer_conflict_copy(&root, "p", "AA", "BB").fixture("prefer by any spelling");

    let written = load_profile_for_edit(&root, "p").fixture("read profile");
    let order: Vec<&str> = {
        let mut mods: Vec<&ProfileModEntry> = written.mods.iter().collect();
        mods.sort_by_key(|entry| entry.load_order);
        mods.iter().map(|entry| entry.id.as_str()).collect()
    };
    assert_eq!(order, vec!["aa", "bb"], "bb loads after aa");
    let rules: Vec<(&str, &str)> = written
        .load_order_rules
        .iter()
        .map(|rule| (rule.before.as_str(), rule.after.as_str()))
        .collect();
    assert_eq!(rules, vec![("aa", "bb")], "the rule names the profile's ids");
    assert!(
        prefer_conflict_copy(&root, "p", "aa", "AA").is_err(),
        "two spellings of one mod are not a pair"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_file_the_profile_skips_is_no_conflict()
{
    // The run never copies a `skip_files` match, but the content index
    // listed it for every mod shipping it: a conflict, and a winner, for
    // a file no run writes.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-compat-skip-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let mut entries = Vec::new();
    for (index, id) in ["early", "late"].into_iter().enumerate()
    {
        let source = state.join("library").join(id).join("source");
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(source.join("payload").join("handling.cfg"), id).fixture("write fixture");
        fs::write(source.join("payload").join("readme.txt"), id).fixture("write fixture");
        let config = state.join("mods").join(id).join("mod.json");
        fs::create_dir_all(config.parent().fixture("config folder")).fixture("create fixture");
        fs::write(
            &config,
            serde_json::json!({
                "version": 1,
                "id": id,
                "package": "x",
                "source_root": source.display().to_string(),
                "enabled": true,
                "install_roots": [{"source": "payload", "target": "data", "kind": "direct", "enabled": true, "optional": false}]
            })
            .to_string(),
        )
        .fixture("write fixture");
        entries.push(serde_json::json!({
            "id": id,
            "enabled": true,
            "load_order": SAMPLE_LOAD_ORDER * (index as i32 + 1),
            "config": config.display().to_string()
        }));
    }
    fs::create_dir_all(state.join("profiles")).fixture("create fixture");
    fs::write(
        state.join("profiles").join("p.json"),
        serde_json::json!({"version": 1, "name": "p", "mods": entries, "skip_files": ["readme.txt"]})
            .to_string(),
    )
    .fixture("write fixture");

    let conflicts = collect_profile_conflicts(&root, "p").fixture("conflicts");

    let targets: Vec<&str> = conflicts.iter().map(|conflict| conflict.target.as_str()).collect();
    assert_eq!(targets, vec!["data/handling.cfg"]);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn conflicts_group_by_adapter_asset_family()
{
    let conflicts = vec![
        conflict_report("models/car.txd"),
        conflict_report("models/car.dff"),
        conflict_report("data/handling.cfg"),
    ];
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-asset-families-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let context = crate::game::GameContext::resolve(&root);
    let groups = group_conflicts_by_asset_family(&context, &conflicts);
    assert_eq!(groups.get("texture").map(Vec::len), Some(1));
    assert_eq!(groups.get("model").map(Vec::len), Some(1));
    assert!(!groups.contains_key("config"));
    let none_context = crate::game::GameContext::resolve(&root.join("nothing"));
    assert!(
        group_conflicts_by_asset_family(&none_context, &conflicts).is_empty(),
        "an unknown adapter declares no asset families"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

fn conflict_report(target: &str) -> ProfileConflict
{
    return ProfileConflict {
        target: target.to_string(),
        providers: vec!["a".to_string(), "b".to_string()],
        winner: "b".to_string(),
        winner_override: None,
        protected: None,
        documentation: false,
        mergeable: false,
    };
}

#[test]
fn only_a_mod_that_wins_none_of_its_copyable_targets_is_shadowed()
{
    let entries = [
        fixture_entry("a.dat", &["old", "new"]),
        fixture_entry("b.dat", &["old", "new"]),
        fixture_entry("unique.dat", &["partial", "new"]),
        fixture_entry("solo.dat", &["partial"]),
        fixture_entry("readme.txt", &["old", "new"]),
    ];
    let shadowed = shadowed_mods(&entries, &BTreeMap::new(), None);
    assert_eq!(shadowed.len(), 1, "only `old` wins nothing: {shadowed:?}");
    let old = shadowed.first().fixture("one shadowed mod");
    assert_eq!(old.mod_id, "old");
    assert_eq!(old.provided, SAMPLE_FILE_COUNT, "documentation does not count");
    assert_eq!(old.winner, "new");
    assert_eq!(old.won_by_winner, SAMPLE_FILE_COUNT);
}

#[test]
fn a_mod_with_an_undecided_claim_is_not_called_shadowed()
{
    let entries = [fixture_entry("a.dat", &["old", "new"])];
    let mut winners = BTreeMap::new();
    winners.insert("a.dat".to_string(), "old".to_string());
    winners.insert("*.dat".to_string(), "new".to_string());
    assert!(
        shadowed_mods(&entries, &winners, None).is_empty(),
        "conflicting winner claims are a different problem, not shadowing"
    );
}

fn fixture_entry(target: &str, providers: &[&str]) -> ContentEntry
{
    return ContentEntry {
        target: target.to_string(),
        category: ContentCategory::Data,
        providers: providers.iter().map(|id| id.to_string()).collect(),
        claims: Vec::new(),
    };
}

#[test]
fn custom_conflict_strategy_plugin_resolves_winner_and_mergeability()
{
    let root = crate::test_support::test_fixture_root("conflict-plugin");
    let plugin = crate::test_support::stub_plugin(
        &root.join("plugin"),
        "seventh.conflicts",
        &["resolve_conflicts"],
        "{\"decisions\":[{\"target\":\"data/handling.cfg\",\"winner\":\"a\",\"mergeable\":true}]}",
    );
    let mut conflicts = vec![ProfileConflict {
        target: "data/handling.cfg".to_string(),
        providers: vec!["a".to_string(), "b".to_string()],
        winner: "b".to_string(),
        winner_override: None,
        protected: None,
        documentation: false,
        mergeable: false,
    }];
    let strategy_id =
        crate::model::StrategyId::parse("seventh-conflicts").expect("valid strategy id");
    super::super::file_conflicts::apply_custom_conflict_strategy_with_plugin(
        &plugin,
        &root,
        &strategy_id,
        &mut conflicts,
    )
    .expect("custom conflict strategy applies");
    assert_eq!(conflicts[0].winner, "a");
    assert!(conflicts[0].mergeable);

    let bad_plugin = crate::test_support::stub_plugin(
        &root.join("bad-plugin"),
        "seventh.bad-conflicts",
        &["resolve_conflicts"],
        "{\"decisions\":[{\"target\":\"data/handling.cfg\",\"winner\":\"missing\"}]}",
    );
    let bad_id = crate::model::StrategyId::parse("bad-conflicts").expect("valid strategy id");
    let error = super::super::file_conflicts::apply_custom_conflict_strategy_with_plugin(
        &bad_plugin,
        &root,
        &bad_id,
        &mut conflicts,
    )
    .expect_err("winner outside the providers is refused");
    assert!(error.to_string().contains("not one of its providers"), "{error}");
    fs::remove_dir_all(&root).expect("remove fixture root");
}
