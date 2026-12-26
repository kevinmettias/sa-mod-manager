use super::*;

#[test]
fn saints_row_bootstrap_uses_each_games_layout()
{
    let sr2 = env::temp_dir().join(format!(
        "sa-mod-manager-bootstrap-sr2-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&sr2).expect("create fixture");
    fs::write(sr2.join("SR2_pc.exe"), b"exe").expect("write fixture");
    let report = collect_bootstrap_report(&sr2);
    assert_eq!(report.errors, 0);
    assert!(report
        .checks
        .iter()
        .any(|check| check.id == "exe" && check.ok));
    fs::remove_dir_all(&sr2).expect("remove fixture");

    // Legacy SR3 keeps its packed data under packfiles/pc.
    let sr3 = env::temp_dir().join(format!(
        "sa-mod-manager-bootstrap-sr3-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&sr3).expect("create fixture");
    fs::write(sr3.join("SaintsRowTheThird.exe"), b"exe").expect("write fixture");
    let missing = collect_bootstrap_report(&sr3);
    assert!(missing.errors >= 1);
    fs::create_dir_all(sr3.join("packfiles").join("pc")).expect("create fixture");
    let complete = collect_bootstrap_report(&sr3);
    assert_eq!(complete.errors, 0);
    fs::remove_dir_all(&sr3).expect("remove fixture");

    // Remastered has no packfiles/ tree.
    let remastered = env::temp_dir().join(format!(
        "sa-mod-manager-bootstrap-sr3r-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&remastered).expect("create fixture");
    fs::write(remastered.join("SRTTR.exe"), b"exe").expect("write fixture");
    let missing_cache = collect_bootstrap_report(&remastered);
    assert!(missing_cache.errors >= 1);
    fs::create_dir_all(remastered.join("cache")).expect("create fixture");
    let report = collect_bootstrap_report(&remastered);
    assert_eq!(report.errors, 0);
    fs::remove_dir_all(&remastered).expect("remove fixture");
}

#[test]
fn gta_v_bootstrap_requires_update_and_x64_data()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-bootstrap-v-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(root.join("update")).expect("create fixture");
    fs::create_dir_all(root.join("x64")).expect("create fixture");
    fs::write(root.join("GTA5.exe"), b"exe").expect("write fixture");
    let report = collect_bootstrap_report(&root);
    assert_eq!(report.errors, 0);
    assert!(report
        .checks
        .iter()
        .any(|check| check.id == "update" && check.ok));
    assert!(report
        .checks
        .iter()
        .any(|check| check.id == "x64" && check.ok));
    fs::remove_dir_all(root.join("x64")).expect("remove fixture");
    let missing = collect_bootstrap_report(&root);
    assert!(missing.errors >= 1);
    assert!(missing
        .checks
        .iter()
        .any(|check| check.id == "x64" && check.required && !check.ok));
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn gta_iv_fusionfix_is_required_only_for_complete_edition()
{
    let legacy = env::temp_dir().join(format!(
        "sa-mod-manager-bootstrap-iv-legacy-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(legacy.join("common")).expect("create fixture");
    fs::create_dir_all(legacy.join("pc")).expect("create fixture");
    fs::write(legacy.join("GTAIV.exe"), b"exe").expect("write fixture");
    let legacy_report = collect_bootstrap_report(&legacy);
    assert_eq!(legacy_report.errors, 0);
    assert!(legacy_report
        .checks
        .iter()
        .any(|check| check.id == "fusionfix" && !check.present));
    fs::remove_dir_all(&legacy).expect("remove fixture");

    let ce = env::temp_dir().join(format!(
        "sa-mod-manager-bootstrap-iv-ce-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(ce.join("common")).expect("create fixture");
    fs::create_dir_all(ce.join("pc")).expect("create fixture");
    fs::create_dir_all(ce.join("update")).expect("create fixture");
    fs::write(ce.join("GTAIV.exe"), b"exe").expect("write fixture");
    fs::write(ce.join("update").join("update.txt"), "Complete Edition")
        .expect("write fixture");
    let ce_report = collect_bootstrap_report(&ce);
    assert!(ce_report.errors >= 1);
    assert!(ce_report
        .checks
        .iter()
        .any(|check| check.id == "fusionfix" && check.required && !check.ok));
    fs::remove_dir_all(&ce).expect("remove fixture");
}

#[test]
fn bundled_gta_iv_v_bootstrap_data_declares_expected_checks()
{
    use crate::capabilities::package_store::{PackageOutcome, PackageRoots, load_packages};
    let roots = PackageRoots {
        configured: Vec::new(),
        installed: PathBuf::from("sa-mod-manager-no-installed-packages"),
        bundled: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages"),
    };
    let set = load_packages(&roots).expect("load bundled packages");
    let spec_for = |game_id: &str| {
        return set
            .records()
            .iter()
            .find_map(|record| match &record.outcome
            {
                PackageOutcome::Loaded(package)
                    if package.is_compiled_adapter() && package.game.as_str() == game_id =>
                {
                    package.bootstrap.clone()
                }
                _ => None,
            })
            .expect("bundled adapter package declares bootstrap data");
    };
    let iv = spec_for("gta-iv");
    assert!(iv.checks.iter().any(|check| check.id == "gtaiv-exe" && check.required));
    let fusionfix = iv
        .checks
        .iter()
        .find(|check| check.id == "fusionfix")
        .expect("FusionFix check");
    assert!(fusionfix.required);
    assert_eq!(fusionfix.required_when_path.as_deref(), Some("update/update.txt"));
    assert_eq!(fusionfix.required_when_contains.as_deref(), Some("complete edition"));
    let v = spec_for("gta-v");
    assert!(v.checks.iter().any(|check| check.id == "exe" && check.required));
    assert!(v
        .checks
        .iter()
        .any(|check| check.id == "x64" && check.directory && check.required));
}

#[test]
fn bundled_gta_sa_bootstrap_data_declares_expected_checks()
{
    use crate::capabilities::package_store::{PackageOutcome, PackageRoots, load_packages};
    let roots = PackageRoots {
        configured: Vec::new(),
        installed: PathBuf::from("sa-mod-manager-no-installed-packages"),
        bundled: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages"),
    };
    let set = load_packages(&roots).expect("load bundled packages");
    let spec = set
        .records()
        .iter()
        .find_map(|record| match &record.outcome
        {
            PackageOutcome::Loaded(package)
                if package.is_compiled_adapter() && package.game.as_str() == "gta-sa" =>
            {
                package.bootstrap.clone()
            }
            _ => None,
        })
        .expect("bundled GTA SA package declares bootstrap data");
    let executable = spec
        .executables
        .iter()
        .find(|executable| executable.id == "exe")
        .expect("GTA SA executable check");
    assert!(executable.require_laa && executable.require_cleo_supported_version);
    for id in ["silent-asi", "modloader-asi", "modloader", "cleo-asi", "cleo"]
    {
        assert!(
            spec.checks.iter().any(|check| check.id == id && check.required),
            "{id} is a required GTA SA check"
        );
    }
    assert!(spec
        .checks
        .iter()
        .any(|check| check.id.starts_with("essentials-") && !check.required));
}

#[test]
fn package_bootstrap_spec_runs_checks_and_large_address_aware_flags()
{
    use crate::capabilities::package_store::{
        BootstrapCheckSpec, BootstrapLaaSpec, BootstrapSpec,
    };
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-bootstrap-spec-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("create fixture");
    let mut pe = vec![0u8; 0x3c];
    pe.extend_from_slice(&0x40u32.to_le_bytes());
    pe.extend_from_slice(b"PE\0\0");
    pe.resize(0x60, 0);
    fs::write(root.join("Game.exe"), pe).expect("write PE fixture");
    let spec = BootstrapSpec {
        strategy: Some(crate::game::BootstrapStrategy::VerificationRules),
        executables: Vec::new(),
        checks: vec![
            BootstrapCheckSpec {
                id: "exe".to_string(),
                label: "Game executable".to_string(),
                path: "Game.exe".to_string(),
                alternatives: Vec::new(),
                required: true,
                required_when_path: None,
                required_when_contains: None,
                directory: false,
            },
            BootstrapCheckSpec {
                id: "mods".to_string(),
                label: "Mods folder".to_string(),
                path: "Mods".to_string(),
                alternatives: Vec::new(),
                required: false,
                required_when_path: None,
                required_when_contains: None,
                directory: true,
            },
        ],
        large_address_aware: vec![BootstrapLaaSpec {
            id: "laa-game".to_string(),
            label: "Game.exe 4GB patch".to_string(),
            path: "Game.exe".to_string(),
            missing_detail: "not large-address-aware (apply the patch)".to_string(),
        }],
    };
    let report = collect_spec_bootstrap(&root, &spec);
    assert_eq!(report.errors, 0);
    assert_eq!(
        report.warnings, 2,
        "the missing Mods folder and the missing large-address-aware flag are warnings"
    );
    let exe = report
        .checks
        .iter()
        .find(|check| check.id == "exe")
        .expect("exe check");
    assert!(exe.ok);
    let laa = report
        .checks
        .iter()
        .find(|check| check.id == "laa-game")
        .expect("large-address-aware check");
    assert!(!laa.present && !laa.ok, "the flag is absent");
    assert_eq!(laa.detail, "not large-address-aware (apply the patch)");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn missing_required_bootstrap_is_an_error()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-bootstrap-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write game executable fixture");
    let report = collect_bootstrap_report(&root);
    assert!(report.errors > 0);
    assert!(report.checks.iter().any(|check| check.id == "exe" && !check.ok));
    fs::remove_dir_all(&root).expect("remove the test fixture");
}

#[test]
fn a_bootstrap_strategy_plugin_returns_validated_checks()
{
    let root = crate::test_support::test_fixture_root("bootstrap-plugin");
    let plugin = crate::test_support::stub_plugin(
        &root.join("plugin"),
        "seventh.bootstrap",
        &["resolve_bootstrap"],
        r#"{"checks":[{"id":"runtime","label":"Runtime","path":"bin/plugin.dll","required":true,"present":true,"ok":true,"detail":"present"}]}"#,
    );
    let strategy_id = crate::model::StrategyId::parse("seventh-bootstrap").expect("valid strategy id");
    let checks = collect_custom_bootstrap_with_plugin(&plugin, &root, &strategy_id)
        .expect("bootstrap plugin returns checks");
    assert_eq!(checks.len(), 1);
    let check = checks.first().expect("the plugin's check");
    assert_eq!(check.id, "runtime");
    assert!(check.ok);

    let bad = crate::test_support::stub_plugin(
        &root.join("bad-plugin"),
        "seventh.bad-bootstrap",
        &["resolve_bootstrap"],
        r#"{"checks":[{"id":"runtime","label":"Runtime","path":"","required":"yes","present":true,"ok":true,"detail":""}]}"#,
    );
    let error = collect_custom_bootstrap_with_plugin(&bad, &root, &strategy_id)
        .expect_err("malformed bootstrap check is refused");
    assert!(error.to_string().contains("boolean `required`"), "{error}");
    crate::test_support::remove_fixture_tree(&root);
}
