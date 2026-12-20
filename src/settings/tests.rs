use super::*;
use super::config_file::merge_config_object;
use super::environment_overrides::EnvironmentSaveDefaults;
use super::game_root_detection::game_root_at_or_above;

/// Fixture values: the config under judgment is what these name.
const SAMPLE_INTERVAL_MINUTES: u64 = 90;
const SAMPLE_STATE_BACKUP_KEEP: usize = 12;
const SAMPLE_OUT_OF_RANGE_INTERVAL: u64 = 999_999;
const SAMPLE_AUTO_CONFIDENCE: f32 = 0.9;
const SAMPLE_REVIEW_CONFIDENCE: f32 = 0.5;
const SAMPLE_WATCH_SECS: u64 = 5;
const SAMPLE_ORDER_PREFIX: u32 = 200;
const SAMPLE_RETENTION: usize = 7;
const SAMPLE_METADATA_INTERVAL: u64 = 120;
const SAMPLE_CLAMP_HIGH: f32 = 9.0;
const SAMPLE_INVERTED_AUTO: f32 = 0.4;

#[test]
fn environment_beats_config_beats_default_for_game_root()
{
    // default: with nothing configured, the game root is auto-detected (or the
    // working directory), i.e. exactly what `resolved_default_game_root` returns.
    let s = resolve_settings(SettingsFile::default(), empty_environment());
    assert_eq!(s.game_root, resolved_default_game_root().path);

    // config overrides default
    let file = SettingsFile {
        game_root: Some(r"D:\Games\GTA SA".to_string()),
        ..Default::default()
    };
    let s = resolve_settings(file, empty_environment());
    assert_eq!(s.game_root, PathBuf::from(r"D:\Games\GTA SA"));

    // env overrides config
    let file = SettingsFile {
        game_root: Some(r"D:\Games\GTA SA".to_string()),
        ..Default::default()
    };
    let env = EnvironmentOverrides {
        game_root: Some(PathBuf::from(r"E:\GTA")),
        ..empty_environment()
    };
    let s = resolve_settings(file, env);
    assert_eq!(s.game_root, PathBuf::from(r"E:\GTA"));
}

#[test]
fn package_roots_override_installed_and_bundled_order()
{
    let file = SettingsFile {
        package_roots: Some(vec!["P".to_string(), "Q".to_string()]),
        ..Default::default()
    };
    let s = resolve_settings(file, empty_environment());
    assert_eq!(s.package_roots, vec![PathBuf::from("P"), PathBuf::from("Q")]);
    let s = resolve_settings(SettingsFile::default(), empty_environment());
    assert!(s.package_roots.is_empty());
}

#[test]
fn config_mod_roots_override_defaults()
{
    let file = SettingsFile {
        mod_roots: Some(vec!["A".to_string(), "B".to_string()]),
        ..Default::default()
    };
    let s = resolve_settings(file, empty_environment());
    assert_eq!(s.mod_roots, vec![PathBuf::from("A"), PathBuf::from("B")]);
}

#[test]
fn unconfigured_mod_roots_default_to_empty()
{
    // No personal path is baked in: an unconfigured scan list is empty, and
    // the CLI turns that into a prompt rather than scanning someone's drive.
    let s = resolve_settings(SettingsFile::default(), empty_environment());
    assert!(s.mod_roots.is_empty());
}

#[test]
fn detect_game_root_walks_up_to_the_install_folder()
{
    let base = env::temp_dir().join(format!(
        "sa-mod-manager-detect-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let install = base.join("Grand Theft Auto San Andreas");
    let nested = install.join("sa-mod-manager").join("target").join("debug");
    fs::create_dir_all(&nested).fixture("the test fixture is created before this assertion reads it");
    fs::write(install.join("gta_sa.exe"), b"").fixture("the test fixture is created before this assertion reads it");

    // Walking up from a deeply nested start finds the folder with the exe;
    // a start with no GTA install above it yields nothing.
    assert_eq!(game_root_at_or_above(&nested), Some(install.clone()));
    assert_eq!(game_root_at_or_above(base.parent().fixture("the test fixture is created before this assertion reads it")), None);
    fs::remove_dir_all(&base).fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn config_rules_extend_builtins_and_classify_custom_patterns()
{
    let builtin_components = builtin_component_rules().len();
    let file = SettingsFile {
        component_rules: vec![ComponentRuleFile {
            component: "cleo".to_string(),
            contains: Vec::new(),
            prefixes: Vec::new(),
            suffixes: vec![".cs4".to_string()],
        }],
        context_rules: vec![ContextRuleFile {
            aliases: vec!["myenb".to_string()],
            hint: "custom".to_string(),
        }],
        ..Default::default()
    };
    let s = resolve_settings(file, empty_environment());

    assert_eq!(s.component_rules.len(), builtin_components + 1);
    // The appended rule classifies a pattern the built-ins would miss.
    let custom = s.component_rules.last().fixture("the test fixture is created before this assertion reads it");
    assert_eq!(custom.component, Component::CLEO);
    assert!(custom.suffixes.iter().any(|suffix| suffix == ".cs4"));
    assert!(s.context_rules.iter().any(|rule| rule.hint == "custom"));
}

#[test]
fn log_level_and_default_profile_default_and_normalize()
{
    // Unset → Info level and the built-in "default" profile.
    let s = resolve_settings(SettingsFile::default(), empty_environment());
    assert_eq!(s.log_level, crate::logging::Level::Info);
    assert_eq!(s.default_profile, "default");

    // An unrecognized log level falls back to Info; the profile name is
    // normalized via safe_name.
    let file = SettingsFile {
        log_level: Some("nonsense".to_string()),
        default_profile: Some("My Profile!".to_string()),
        ..Default::default()
    };
    let s = resolve_settings(file, empty_environment());
    assert_eq!(s.log_level, crate::logging::Level::Info);
    assert_eq!(s.default_profile, safe_name("My Profile!"));
}

#[test]
fn update_check_settings_default_and_normalize()
{
    let s = resolve_settings(SettingsFile::default(), empty_environment());
    assert_eq!(s.update.scope, "library");
    assert!(!s.update.on_start);
    assert_eq!(s.update.interval_minutes, 0);
    assert!(!s.update.stop_on_error);

    assert!(!s.save.auto_recover);
    let file = SettingsFile {
        update: UpdateDefaultsFile {
            scope: Some("PROFILE".to_string()),
            on_start: Some(true),
            interval_minutes: Some(SAMPLE_INTERVAL_MINUTES),
            stop_on_error: Some(true),
        },
        save: SaveDefaultsFile {
            auto_recover: Some(true),
            ..Default::default()
        },
        state_backup_mode: Some("destructive-only".to_string()),
        state_backup_keep: Some(SAMPLE_STATE_BACKUP_KEEP),
        allow_cloud_saves: Some(true),
        vfs_provider_sha256: Some("ABC123".to_string()),
        ..Default::default()
    };
    let s = resolve_settings(file, empty_environment());
    assert_eq!(s.update.scope, "profile");
    assert!(s.update.on_start);
    assert_eq!(s.update.interval_minutes, SAMPLE_INTERVAL_MINUTES);
    assert!(s.update.stop_on_error);
    assert!(s.save.auto_recover);
    assert_eq!(
        s.vfs_provider_sha256.as_deref(),
        Some("sha256:abc123")
    );

    let file = SettingsFile {
        update: UpdateDefaultsFile {
            scope: Some("nonsense".to_string()),
            interval_minutes: Some(SAMPLE_OUT_OF_RANGE_INTERVAL),
            ..Default::default()
        },
        ..Default::default()
    };
    let s = resolve_settings(file, empty_environment());
    assert_eq!(s.update.scope, "library");
    assert_eq!(s.update.interval_minutes, UPDATE_CHECK_MAX_INTERVAL_MINUTES);
}

#[test]
fn unknown_component_key_stays_an_open_key()
{
    let file = SettingsFile {
        component_rules: vec![ComponentRuleFile {
            component: "not-a-component".to_string(),
            contains: vec!["x".to_string()],
            prefixes: Vec::new(),
            suffixes: Vec::new(),
        }],
        ..Default::default()
    };
    let s = resolve_settings(file, empty_environment());
    assert_eq!(s.component_rules.len(), builtin_component_rules().len() + 1);
    let custom = s
        .component_rules
        .last()
        .expect("the configured open component rule");
    assert_eq!(custom.component.key(), "not-a-component");
}

#[test]
fn config_merge_preserves_unmodeled_keys()
{
    let mut root = serde_json::json!({
        "game_root": "G",
        "custom_extension": {"keep": true},
    });
    let object = root.as_object_mut().fixture("object");
    merge_config_object(
        object,
        &serde_json::json!({
            "update_check_scope": "profile",
            "update_stop_on_error": true,
        }),
    );
    assert_eq!(root.pointer("/update_check_scope"), Some(&serde_json::json!("profile")));
    assert_eq!(root.pointer("/update_stop_on_error"), Some(&serde_json::json!(true)));
    assert_eq!(root.pointer("/game_root"), Some(&serde_json::json!("G")));
    assert_eq!(root.pointer("/custom_extension/keep"), Some(&serde_json::json!(true)));
}

#[test]
fn example_config_round_trips_through_serde()
{
    let example = SettingsFile {
        game_root: Some("G".to_string()),
        mod_roots: Some(vec!["M".to_string()]),
        package_roots: Some(vec!["P".to_string()]),
        seven_zip: None,
        readme_auto_confidence: Some(SAMPLE_AUTO_CONFIDENCE),
        readme_review_confidence: Some(SAMPLE_REVIEW_CONFIDENCE),
        pending_run_watch_secs: Some(SAMPLE_WATCH_SECS),
        modloader_order_prefix: Some(SAMPLE_ORDER_PREFIX),
        component_rules: vec![ComponentRuleFile {
            component: "asi".to_string(),
            contains: Vec::new(),
            prefixes: Vec::new(),
            suffixes: vec![".asi2".to_string()],
        }],
        context_rules: Vec::new(),
        infrastructure_checks: vec![InfrastructureCheckFile {
            label: "ASI loader (dinput8)".to_string(),
            path: "dinput8.dll".to_string(),
        }],
        default_launch_args: vec!["-nointro".to_string()],
        default_launch_environment: BTreeMap::from([("K".to_string(), "V".to_string())]),
        log_level: Some("debug".to_string()),
        default_profile: Some("racing".to_string()),
        save: SaveDefaultsFile {
            root: Some("S".to_string()),
            backup_mode: Some("snapshot".to_string()),
            backup_dir: Some("B".to_string()),
            retention: Some(SAMPLE_RETENTION),
            auto_recover: Some(true),
        },
        dependency_catalog: Some("D".to_string()),
        compatibility_rules: None,
        launcher: Some("PlayGTAIV.exe".to_string()),
        update: UpdateDefaultsFile {
            scope: Some("profile".to_string()),
            on_start: Some(true),
            interval_minutes: Some(SAMPLE_METADATA_INTERVAL),
            stop_on_error: Some(true),
        },
        state_backup_mode: Some("destructive-only".to_string()),
        state_backup_keep: Some(SAMPLE_STATE_BACKUP_KEEP),
        allow_cloud_saves: Some(true),
        hosted_metadata_on_import: Some(true),
        environment_trash_keep: Some(1),
        vfs_provider_sha256: Some("ABC123".to_string()),
    };
    let text = serde_json::to_string_pretty(&example).fixture("the test fixture is created before this assertion reads it");
    let parsed: SettingsFile = serde_json::from_str(&text).fixture("the test fixture is created before this assertion reads it");
    let resolved = resolve_settings(parsed, empty_environment());
    assert_eq!(resolved.game_root, PathBuf::from("G"));
    assert_eq!(resolved.mod_roots, vec![PathBuf::from("M")]);
    assert_eq!(
        resolved.component_rules.len(),
        builtin_component_rules().len() + 1
    );
    // Behavioral tunables round-trip through the config too.
    assert!((resolved.readme_auto_confidence - SAMPLE_AUTO_CONFIDENCE).abs() < f32::EPSILON);
    assert!((resolved.readme_review_confidence - SAMPLE_REVIEW_CONFIDENCE).abs() < f32::EPSILON);
    assert_eq!(resolved.pending_run_watch_secs, SAMPLE_WATCH_SECS);
    assert_eq!(resolved.modloader_order_prefix, SAMPLE_ORDER_PREFIX);
    // Configured infrastructure checks round-trip and drop blank entries.
    assert_eq!(
        resolved.infrastructure_checks,
        vec![(
            "ASI loader (dinput8)".to_string(),
            "dinput8.dll".to_string()
        )]
    );
    // Default launch args/env round-trip through the config too.
    assert_eq!(resolved.default_launch_args, vec!["-nointro".to_string()]);
    assert_eq!(
        resolved.default_launch_environment.get("K").map(String::as_str),
        Some("V")
    );
    // Log level and default profile round-trip and normalize.
    assert_eq!(resolved.log_level, crate::logging::Level::Debug);
    assert_eq!(resolved.default_profile, "racing");
    assert!(resolved.update.stop_on_error);
}

#[test]
fn behavioral_tunables_default_and_clamp()
{
    // Defaults when unset.
    let s = resolve_settings(SettingsFile::default(), empty_environment());
    assert!((s.readme_auto_confidence - DEFAULT_README_AUTO_CONFIDENCE).abs() < f32::EPSILON);
    assert_eq!(s.pending_run_watch_secs, DEFAULT_PENDING_RUN_WATCH_SECS);
    assert_eq!(s.modloader_order_prefix, DEFAULT_MODLOADER_ORDER_PREFIX);

    // Out-of-range confidence is clamped; a zero interval falls back to default.
    let file = SettingsFile {
        readme_auto_confidence: Some(SAMPLE_CLAMP_HIGH),
        readme_review_confidence: Some(-1.0),
        pending_run_watch_secs: Some(0),
        ..Default::default()
    };
    let s = resolve_settings(file, empty_environment());
    assert!((s.readme_auto_confidence - 1.0).abs() < f32::EPSILON);
    assert!((s.readme_review_confidence - 0.0).abs() < f32::EPSILON);
    assert_eq!(s.pending_run_watch_secs, DEFAULT_PENDING_RUN_WATCH_SECS);

    // An inverted config (review above auto) is pulled down to auto so the
    // needs-review band never becomes unreachable.
    let inverted = SettingsFile {
        readme_auto_confidence: Some(SAMPLE_INVERTED_AUTO),
        readme_review_confidence: Some(SAMPLE_AUTO_CONFIDENCE),
        ..Default::default()
    };
    let s = resolve_settings(inverted, empty_environment());
    assert!(s.readme_review_confidence <= s.readme_auto_confidence);
    assert!((s.readme_review_confidence - SAMPLE_INVERTED_AUTO).abs() < f32::EPSILON);
}

#[test]
fn bundled_component_recognition_package_matches_compiled_component_rules()
{
    let roots = crate::capabilities::PackageRoots {
        configured: Vec::new(),
        installed: PathBuf::from("sa-mod-manager-no-installed-packages"),
        bundled: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages"),
    };
    let packages = crate::capabilities::load_packages(&roots).expect("load bundled packages");
    let mut from_package = super::resolution::component_rules_from_packages(&packages);
    let mut compiled = builtin_component_rules();
    let summarize = |rules: &mut Vec<ComponentRule>| -> Vec<(Component, Vec<String>, Vec<String>, Vec<String>)> {
        rules.sort_by(|left, right| {
            left.component
                .cmp(&right.component)
                .then_with(|| left.contains.cmp(&right.contains))
                .then_with(|| left.prefixes.cmp(&right.prefixes))
                .then_with(|| left.suffixes.cmp(&right.suffixes))
        });
        return rules
            .drain(..)
            .map(|rule| (rule.component, rule.contains, rule.prefixes, rule.suffixes))
            .collect();
    };
    assert_eq!(summarize(&mut from_package), summarize(&mut compiled));
}

#[test]
fn bundled_context_rules_package_matches_compiled_context_rules()
{
    let roots = crate::capabilities::PackageRoots {
        configured: Vec::new(),
        installed: PathBuf::from("sa-mod-manager-no-installed-packages"),
        bundled: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages"),
    };
    let packages = crate::capabilities::load_packages(&roots).expect("load bundled packages");
    let mut from_package: Vec<(Vec<String>, String)> =
        super::resolution::context_rules_from_packages(&packages)
            .into_iter()
            .map(|rule| (rule.aliases, rule.hint))
            .collect();
    let mut compiled: Vec<(Vec<String>, String)> = builtin_context_rules()
        .into_iter()
        .map(|rule| (rule.aliases, rule.hint))
        .collect();
    from_package.sort();
    compiled.sort();
    assert_eq!(from_package, compiled);
}

#[test]
fn package_component_rules_keep_open_component_ids()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-open-component-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    let package = root.join("packages").join("open-rules");
    fs::create_dir_all(&package).expect("create package directory");
    fs::write(
        package.join("package.toml"),
        "id = \"open-rules\"\nversion = \"0.1.0\"\ncontract = \"1.0-draft\"\nadapter = \"open-rules\"\ncapabilities = [\"components\"]\ndepends = []\n",
    )
    .expect("write package manifest");
    fs::write(
        package.join("components.toml"),
        "[[component]]\nid = \"seventh-route\"\nsuffixes = [\".sev\"]\n",
    )
    .expect("write component rule");
    let packages = crate::capabilities::load_packages(&crate::capabilities::PackageRoots {
        configured: vec![root.join("packages")],
        installed: root.join("installed"),
        bundled: root.join("bundled"),
    })
    .expect("load packages");
    let rules = super::resolution::component_rules_from_packages(&packages);
    assert_eq!(rules.len(), 1);
    assert_eq!(
        rules[0].component,
        Component::custom(crate::prelude::ComponentId::parse("seventh-route").expect("id"))
    );
    let mut paths = BTreeSet::new();
    super::super::parsing::classify_component("pack.thing.sev", &mut paths);
    assert!(paths.is_empty(), "the settings singleton is not this temp registry");
    fs::remove_dir_all(&root).expect("remove fixture");
}

fn empty_environment() -> EnvironmentOverrides
{
    return EnvironmentOverrides {
        game_root: None,
        mod_roots: None,
        package_roots: None,
        seven_zip: None,
        save: EnvironmentSaveDefaults {
            root: None,
            backup_mode: None,
            backup_dir: None,
            retention: None,
        },
        dependency_catalog: None,
        compatibility_rules: None,
        launcher: None,
    };
}
