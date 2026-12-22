use super::*;

const TEST_VERSION: &str = "0.1.0";

fn temp_root(name: &str) -> PathBuf
{
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-package-store-{name}-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&root).expect("create test root");
    return root;
}

fn roots_under(root: &Path) -> PackageRoots
{
    return PackageRoots {
        configured: Vec::new(),
        installed: root.join("installed"),
        bundled: root.join("bundled"),
    };
}

fn manifest_text(id: &str, adapter: &str, contract: &str) -> String
{
    return format!(
        "id = \"{id}\"\nversion = \"{TEST_VERSION}\"\ncontract = \"{contract}\"\nadapter = \"{adapter}\"\ncapabilities = [\"save-layout\"]\n"
    );
}

fn write_package(root: &Path, id: &str, text: &str)
{
    let directory = root.join(id);
    fs::create_dir_all(&directory).expect("create package directory");
    fs::write(directory.join(PACKAGE_MANIFEST_NAME), text).expect("write package manifest");
    let Ok(parsed) = toml::from_str::<toml::Value>(text) else
    {
        return;
    };
    let Some(capabilities) = parsed
        .get("capabilities")
        .and_then(toml::Value::as_array)
    else
    {
        return;
    };
    for capability in capabilities
    {
        let file = match capability.as_str()
        {
            Some("save-layout") => Some("save-layout.toml"),
            Some("progress") => Some("progress.toml"),
            Some("world-map") => Some("world-map.toml"),
            Some("discovery") => Some("discovery.toml"),
            Some("placement") => Some("placement.toml"),
            Some("saves") => Some("saves.toml"),
            Some("codecs") => Some("codecs.toml"),
            _ => None,
        };
        if let Some(file) = file
        {
            fs::write(directory.join(file), "").expect("write capability file");
        }
    }
}

fn write_manifest_package(root: &Path, id: &str, adapter: &str, contract: &str)
{
    let text = manifest_text(id, adapter, contract);
    write_package(root, id, &text);
}

fn loaded_record<'a>(set: &'a PackageSet, id: &str) -> &'a LoadedPackage
{
    let record = set
        .records()
        .iter()
        .find(|record| record.id == id)
        .expect("package record exists");
    let PackageOutcome::Loaded(package) = &record.outcome else
    {
        panic!("package {id} did not load: {:?}", record.outcome);
    };
    return package;
}

#[test]
fn package_store_lists_sorted_and_installed_overrides_bundled()
{
    let root = temp_root("override");
    let roots = roots_under(&root);
    let first_adapter = ADAPTER_SA;
    let second_adapter = ADAPTER_IV;
    let compiled = |id: &str, adapter: &str| {
        manifest_text(id, adapter, HOST_CONTRACT).replace(
            "capabilities = [\"save-layout\"]",
            "capabilities = [\"save-layout\"]\ncompiled_adapter = true",
        )
    };
    write_package(&roots.bundled, "alpha", &compiled("alpha", first_adapter));
    write_package(&roots.bundled, "zeta", &compiled("zeta", first_adapter));
    let replacement = format!(
        "id = \"zeta\"\nversion = \"9.0.0\"\ncontract = \"{HOST_CONTRACT}\"\nadapter = \"{second_adapter}\"\ncompiled_adapter = true\ncapabilities = [\"progress\"]\n"
    );
    write_package(&roots.installed, "zeta", &replacement);

    let set = load_packages(&roots).expect("load packages");

    let ids: Vec<&str> = set.records().iter().map(|record| record.id.as_str()).collect();
    assert_eq!(ids, vec!["alpha", "zeta"]);
    let alpha = set.records().first().expect("alpha record");
    assert_eq!(alpha.source, PackageSourceKind::Bundled);
    assert_eq!(alpha.source_root, roots.bundled);
    let zeta = set.records().get(1).expect("zeta record");
    assert_eq!(zeta.source, PackageSourceKind::Installed);
    assert_eq!(zeta.source_root, roots.installed);
    assert_eq!(loaded_record(&set, "zeta").version, "9.0.0");
    assert_eq!(
        loaded_record(&set, "zeta").capabilities,
        vec![CapabilityId::parse("progress").expect("a valid capability id")]
    );
    assert_eq!(
        set.find(&GameId::parse(ADAPTER_SA).expect("game id")).map(|record| record.id.as_str()),
        Some("alpha")
    );
    assert_eq!(
        set.find(&GameId::parse(ADAPTER_IV).expect("game id")).map(|record| record.id.as_str()),
        Some("zeta")
    );
    assert!(set.find(&GameId::parse(ADAPTER_V).expect("game id")).is_none());
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn package_store_content_identity_is_the_tree_digest_and_changes_with_content()
{
    let root = temp_root("identity");
    let roots = roots_under(&root);
    let adapter = ADAPTER_SA;
    let manifest = manifest_text("alpha", adapter, HOST_CONTRACT);
    write_package(&roots.bundled, "alpha", &manifest);
    let directory = roots.bundled.join("alpha");
    let notes = directory.join("data").join("notes.txt");
    fs::create_dir_all(directory.join("data")).expect("create data directory");
    fs::write(&notes, "first").expect("write package data");

    let set = load_packages(&roots).expect("load packages");
    let first_identity = loaded_record(&set, "alpha").content_identity.clone();
    let manifest_path = directory.join(PACKAGE_MANIFEST_NAME);
    let layout_path = directory.join("save-layout.toml");
    let mut entries = vec![
        TreeFile {
            path: "data/notes.txt".to_string(),
            size: 5,
            sha256: sha256_file(&notes).expect("hash notes"),
        },
        TreeFile {
            path: "package.toml".to_string(),
            size: u64::try_from(manifest.len()).expect("manifest size fits u64"),
            sha256: sha256_file(&manifest_path).expect("hash manifest"),
        },
        TreeFile {
            path: "save-layout.toml".to_string(),
            size: 0,
            sha256: sha256_file(&layout_path).expect("hash layout"),
        },
    ];
    assert_eq!(first_identity, tree_digest(&mut entries));

    fs::write(&notes, "second").expect("edit package data");
    let changed = load_packages(&roots).expect("load packages again");
    assert_ne!(first_identity, loaded_record(&changed, "alpha").content_identity);
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn package_store_refuses_newer_contract_as_skew_naming_both_versions()
{
    let root = temp_root("skew");
    let roots = roots_under(&root);
    let adapter = ADAPTER_SA;
    write_manifest_package(&roots.bundled, "newer", adapter, "1.1");
    write_manifest_package(&roots.bundled, "release", adapter, "1.0");

    let set = load_packages(&roots).expect("load packages");

    let newer = set.records().first().expect("newer record");
    assert_eq!(
        newer.outcome,
        PackageOutcome::Skew {
            package_contract: "1.1".to_string(),
            host_contract: HOST_CONTRACT.to_string(),
        }
    );
    let release = set.records().get(1).expect("release record");
    assert_eq!(
        release.outcome,
        PackageOutcome::Skew {
            package_contract: "1.0".to_string(),
            host_contract: HOST_CONTRACT.to_string(),
        }
    );
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn package_store_rejects_unknown_keys_only_under_host_contract()
{
    let root = temp_root("contracts");
    let roots = roots_under(&root);
    let adapter = ADAPTER_SA;
    let mut strict_text = manifest_text("strict-package", adapter, HOST_CONTRACT);
    strict_text.push_str("mystery = true\n");
    write_package(&roots.bundled, "strict-package", &strict_text);
    let mut older_text = manifest_text("older", adapter, "0.9");
    older_text.push_str("mystery = true\n");
    write_package(&roots.bundled, "older", &older_text);

    let set = load_packages(&roots).expect("load packages");

    let strict_record = set
        .records()
        .iter()
        .find(|record| record.id == "strict-package")
        .expect("strict record exists");
    match &strict_record.outcome
    {
        PackageOutcome::Rejected { reason } => assert!(reason.contains("mystery"), "{reason}"),
        other => panic!("expected rejection, got {other:?}"),
    }
    let older_record = set
        .records()
        .iter()
        .find(|record| record.id == "older")
        .expect("older record exists");
    assert!(matches!(older_record.outcome, PackageOutcome::Loaded(_)));
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn package_store_rejects_invalid_manifests_with_reasons()
{
    let root = temp_root("rejections");
    let roots = roots_under(&root);
    let adapter = ADAPTER_SA;
    fs::create_dir_all(roots.bundled.join("missing-manifest")).expect("create directory");
    write_package(&roots.bundled, "invalid-toml", "not = [valid");
    write_manifest_package(&roots.bundled, "bad-contract", adapter, "banana");
    write_manifest_package(&roots.bundled, "bad-adapter", "Not An Adapter", HOST_CONTRACT);
    let wrong_id = manifest_text("different-id", adapter, HOST_CONTRACT);
    write_package(&roots.bundled, "wrong-id", &wrong_id);
    let bad_capabilities = format!(
        "id = \"bad-capabilities\"\nversion = \"{TEST_VERSION}\"\ncontract = \"{HOST_CONTRACT}\"\nadapter = \"{adapter}\"\ncapabilities = \"save-layout\"\n"
    );
    write_package(&roots.bundled, "bad-capabilities", &bad_capabilities);

    let set = load_packages(&roots).expect("load packages");

    let mut reasons = BTreeMap::new();
    for record in set.records()
    {
        match &record.outcome
        {
            PackageOutcome::Rejected { reason } =>
            {
                reasons.insert(record.id.as_str(), reason.as_str());
            }
            other => panic!("{} should be rejected, got {other:?}", record.id),
        }
    }
    assert!(reasons.get("missing-manifest").expect("reason").contains("package.toml"));
    assert!(reasons.get("invalid-toml").expect("reason").contains("invalid"));
    assert!(reasons.get("bad-contract").expect("reason").contains("banana"));
    assert!(reasons.get("bad-adapter").expect("reason").contains("Not An Adapter"));
    assert!(reasons.get("wrong-id").expect("reason").contains("does not match"));
    assert!(reasons.get("bad-capabilities").expect("reason").contains("array of strings"));
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn package_store_loads_an_external_game_package_without_a_compiled_adapter()
{
    let root = temp_root("external-game");
    let roots = roots_under(&root);
    write_manifest_package(&roots.bundled, "seventh-game", "the-seventh-game", HOST_CONTRACT);

    let set = load_packages(&roots).expect("load packages");

    let external = loaded_record(&set, "seventh-game");
    assert_eq!(external.game.as_str(), "the-seventh-game");
    assert_eq!(external.is_compiled_adapter(), false, "no compiled adapter is silently borrowed");
    assert!(set.find_by_game(&external.game).is_some());
    assert!(set.find(&GameId::parse(ADAPTER_SA).expect("game id")).is_none());
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn package_store_rejects_legacy_strategies_metadata_in_game_toml()
{
    let root = temp_root("legacy-strategies");
    let roots = roots_under(&root);
    let directory = roots.bundled.join("legacy-strategies");
    fs::create_dir_all(&directory).expect("create package directory");
    fs::write(
        directory.join(PACKAGE_MANIFEST_NAME),
        format!(
            "id = \"legacy-strategies\"\nversion = \"{TEST_VERSION}\"\ncontract = \"{HOST_CONTRACT}\"\nadapter = \"legacy-game\"\ncapabilities = [\"game\"]\n"
        ),
    )
    .expect("write package manifest");
    fs::write(
        directory.join("game.toml"),
        "[game]\nname = \"Legacy Game\"\n\n[strategies]\nplacement = \"modloader\"\ndeployment = \"copy\"\nload_order = \"none\"\nconflict = \"path\"\nlaunch = \"exe\"\nsaves = \"legacy\"\nbootstrap = \"legacy\"\n",
    )
    .expect("write game metadata");

    let set = load_packages(&roots).expect("load packages");
    let record = set
        .records()
        .iter()
        .find(|record| record.id == "legacy-strategies")
        .expect("legacy record exists");
    match &record.outcome
    {
        PackageOutcome::Rejected { reason } =>
        {
            assert!(
                reason.contains("strategies") && reason.contains("placement.toml"),
                "rejection names the strategy policy files: {reason}"
            );
        }
        other => panic!("expected legacy strategies metadata to be rejected, got {other:?}"),
    }
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn package_store_rejects_unknown_strategies_in_every_policy_file()
{
    let root = temp_root("unknown-strategy");
    let roots = roots_under(&root);
    let cases = [
        (
            "placement",
            "placement.toml",
            "strategy = \"modloader\"\n[destinations]\n\"direct-managed\" = \".\"\n",
        ),
        (
            "saves",
            "saves.toml",
            "[saves]\nstrategy = \"gta-sa\"\nsuffixes = [\".sv7\"]\n",
        ),
        (
            "bootstrap",
            "bootstrap.toml",
            "strategy = \"gta-sa\"\n",
        ),
        (
            "deployment",
            "deployment.toml",
            "[deployment]\nstrategy = \"copy-links\"\n",
        ),
        (
            "conflicts",
            "conflicts.toml",
            "[conflicts]\nstrategy = \"last-writer\"\n",
        ),
        (
            "load-order",
            "load-order.toml",
            "[load_order]\nstrategy = \"random\"\n",
        ),
        (
            "launch",
            "launch.toml",
            "[launch]\nstrategy = \"steam\"\n",
        ),
    ];
    for (capability, file, contents) in cases
    {
        let id = format!("bad-{capability}");
        let directory = roots.bundled.join(&id);
        fs::create_dir_all(&directory).expect("create package directory");
        fs::write(
            directory.join(PACKAGE_MANIFEST_NAME),
            format!(
                "id = \"{id}\"\nversion = \"{TEST_VERSION}\"\ncontract = \"{HOST_CONTRACT}\"\nadapter = \"bad-{capability}-game\"\ncapabilities = [\"{capability}\"]\n"
            ),
        )
        .expect("write package manifest");
        fs::write(directory.join(file), contents).expect("write policy file");
    }

    let set = load_packages(&roots).expect("load packages");
    for (capability, _, _) in cases
    {
        let id = format!("bad-{capability}");
        let record = set
            .records()
            .iter()
            .find(|record| record.id == id)
            .expect("rejected package is listed");
        match &record.outcome
        {
            PackageOutcome::Rejected { reason } =>
            {
                assert!(
                    reason.contains(capability) && reason.contains("not supported"),
                    "unknown {capability} strategy is rejected by name: {reason}"
                );
            }
            other => panic!("expected {capability} unknown strategy to be rejected, got {other:?}"),
        }
    }
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn bundled_policy_files_declare_a_supported_strategy()
{
    let packages = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages");
    let placement_ids: Vec<&str> = crate::game::PlacementStrategy::ALL
        .iter()
        .map(|strategy| strategy.id())
        .collect();
    let save_ids: Vec<&str> = crate::game::SaveStrategy::ALL
        .iter()
        .map(|strategy| strategy.id())
        .collect();
    let bootstrap_ids: Vec<&str> = crate::game::BootstrapStrategy::ALL
        .iter()
        .map(|strategy| strategy.id())
        .collect();
    let mut directories: Vec<PathBuf> = fs::read_dir(&packages)
        .expect("read bundled packages")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    directories.sort();
    let mut checked = 0usize;
    for directory in directories
    {
        for (file, table, kind, known) in [
            ("placement.toml", None, "placement", placement_ids.as_slice()),
            ("saves.toml", Some("saves"), "saves", save_ids.as_slice()),
            ("bootstrap.toml", None, "bootstrap", bootstrap_ids.as_slice()),
        ]
        {
            let path = directory.join(file);
            if !path.is_file()
            {
                continue;
            }
            let text = fs::read_to_string(&path).expect("read policy file");
            let parsed: toml::Value = toml::from_str(&text).expect("parse policy file");
            let section = match table
            {
                Some(name) => parsed.get(name),
                None => Some(&parsed),
            };
            let strategy = section
                .and_then(|value| value.get("strategy"))
                .and_then(toml::Value::as_str);
            let Some(strategy) = strategy
            else
            {
                panic!("{} must declare a {kind} strategy explicitly", path.display());
            };
            assert!(
                known.contains(&strategy),
                "{} declares unsupported {kind} strategy `{strategy}` (known: {known:?})",
                path.display()
            );
            checked = checked.saturating_add(1);
        }
    }
    assert!(
        checked >= SAMPLE_BUNDLED_POLICY_FILE_COUNT,
        "expected bundled policy files to be declared, checked {checked}"
    );
}

/// Fixture value: six adapter packages with placement, eight saves policies
/// (including shared fragments) and six bootstrap policies.
const SAMPLE_BUNDLED_POLICY_FILE_COUNT: usize = 21;

#[test]
fn package_store_validates_discovery_spec_names()
{
    let root = temp_root("discovery-names");
    let roots = roots_under(&root);
    let discovery_manifest = |id: &str, game: &str| {
        format!(
            "id = \"{id}\"\nversion = \"{TEST_VERSION}\"\ncontract = \"{HOST_CONTRACT}\"\nadapter = \"{game}\"\ncapabilities = [\"discovery\"]\n"
        )
    };
    write_package(&roots.bundled, "escape", &discovery_manifest("escape", "escape-game"));
    fs::write(
        roots.bundled.join("escape").join("discovery.toml"),
        "[discovery]\nexecutables = [\"../escape.exe\"]\n",
    )
    .expect("write discovery spec");
    write_package(&roots.bundled, "valid", &discovery_manifest("valid", "valid-game"));
    fs::write(
        roots.bundled.join("valid").join("discovery.toml"),
        "[discovery]\nexecutables = [\"Valid.exe\"]\nnested_roots = [\"Game\"]\nloaders = [\"ValidProxy.dll\"]\ndirectories = [\"Data\"]\n",
    )
    .expect("write discovery spec");

    let set = load_packages(&roots).expect("load packages");

    match &set
        .records()
        .iter()
        .find(|record| record.id == "escape")
        .expect("escape record")
        .outcome
    {
        PackageOutcome::Rejected { reason } => assert!(reason.contains("../escape.exe"), "{reason}"),
        other => panic!("expected rejection, got {other:?}"),
    }
    let valid = loaded_record(&set, "valid");
    let discovery = valid.discovery.as_ref().expect("a discovery spec");
    assert_eq!(discovery.executables, vec!["Valid.exe".to_string()]);
    assert_eq!(discovery.nested_roots, vec!["Game".to_string()]);
    assert_eq!(discovery.loaders, vec!["ValidProxy.dll".to_string()]);
    assert_eq!(discovery.directories, vec!["Data".to_string()]);
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn package_store_validates_placement_destinations()
{
    let root = temp_root("placement");
    let roots = roots_under(&root);
    let manifest = |id: &str, game: &str| {
        format!(
            "id = \"{id}\"\nversion = \"{TEST_VERSION}\"\ncontract = \"{HOST_CONTRACT}\"\nadapter = \"{game}\"\ncapabilities = [\"placement\"]\n"
        )
    };
    write_package(&roots.bundled, "valid-map", &manifest("valid-map", "valid-game"));
    fs::write(
        roots.bundled.join("valid-map").join("placement.toml"),
        "keep_unknown_folders = true\n\n[destinations]\n\"direct-managed\" = \"mods/{package}\"\n\"asi\" = \"plugins\"\n\n[overlay]\nfolders = [\"Data\"]\nroot_aliases = [\"Seventh Game\"]\n",
    )
    .expect("write placement spec");
    write_package(&roots.bundled, "escaping-map", &manifest("escaping-map", "escape-game"));
    fs::write(
        roots.bundled.join("escaping-map").join("placement.toml"),
        "[destinations]\n\"asi\" = \"../outside\"\n",
    )
    .expect("write placement spec");

    let set = load_packages(&roots).expect("load packages");

    let valid = loaded_record(&set, "valid-map");
    let placement = valid.placement.as_ref().expect("a placement spec");
    assert_eq!(
        placement
            .destinations
            .get(&DestinationId::parse("direct-managed").expect("valid destination id"))
            .map(String::as_str),
        Some("mods/{package}")
    );
    assert_eq!(placement.overlay_folders, vec!["Data".to_string()]);
    assert_eq!(placement.root_aliases, vec!["Seventh Game".to_string()]);
    assert!(placement.keep_unknown_folders);
    match &set
        .records()
        .iter()
        .find(|record| record.id == "escaping-map")
        .expect("escaping-map record")
        .outcome
    {
        PackageOutcome::Rejected { reason } => assert!(reason.contains("../outside"), "{reason}"),
        other => panic!("expected rejection, got {other:?}"),
    }
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn package_dependencies_resolve_versions_and_order()
{
    let root = temp_root("dependencies");
    let roots = roots_under(&root);
    let manifest = |id: &str, version: &str, depends: &str| {
        format!(
            "id = \"{id}\"\nversion = \"{version}\"\ncontract = \"{HOST_CONTRACT}\"\nadapter = \"{id}\"\ncapabilities = []\ndepends = [{depends}]\n"
        )
    };
    write_package(
        &roots.bundled,
        "z-engine",
        &manifest("z-engine", "1.2.0", ""),
    );
    write_package(
        &roots.bundled,
        "a-game",
        &manifest("a-game", "0.1.0", "\"z-engine >= 1.0.0\""),
    );
    write_package(
        &roots.bundled,
        "too-new",
        &manifest("too-new", "0.1.0", "\"z-engine >= 2.0.0\""),
    );
    write_package(
        &roots.bundled,
        "absent",
        &manifest("absent", "0.1.0", "\"not-here\""),
    );

    let set = load_packages(&roots).expect("load packages");

    assert_eq!(loaded_record(&set, "z-engine").version, "1.2.0");
    assert_eq!(loaded_record(&set, "a-game").version, "0.1.0");
    for id in ["too-new", "absent"]
    {
        let record = set
            .records()
            .iter()
            .find(|record| record.id == id)
            .expect("record exists");
        assert!(
            matches!(record.outcome, PackageOutcome::Rejected { .. }),
            "{id} should be rejected: {:?}",
            record.outcome
        );
    }
    let ordered: Vec<&str> = set
        .dependency_order()
        .iter()
        .map(|record| record.id.as_str())
        .collect();
    assert_eq!(ordered, vec!["z-engine", "a-game"], "a dependency comes first");
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn package_dependency_cycles_are_rejected()
{
    let root = temp_root("dependency-cycle");
    let roots = roots_under(&root);
    for (id, dependency) in [("cycle-a", "cycle-b"), ("cycle-b", "cycle-a")]
    {
        let text = format!(
            "id = \"{id}\"\nversion = \"{TEST_VERSION}\"\ncontract = \"{HOST_CONTRACT}\"\nadapter = \"{id}\"\ncapabilities = []\ndepends = [\"{dependency}\"]\n"
        );
        write_package(&roots.bundled, id, &text);
    }

    let set = load_packages(&roots).expect("load packages");

    for record in set.records()
    {
        match &record.outcome
        {
            PackageOutcome::Rejected { reason } => assert!(reason.contains("cycle"), "{reason}"),
            other => panic!("{} should be rejected, got {other:?}", record.id),
        }
    }
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn package_store_parses_saves_specs_and_matches_names()
{
    let root = temp_root("saves-capability");
    let roots = roots_under(&root);
    let manifest = |id: &str| {
        format!(
            "id = \"{id}\"\nversion = \"{TEST_VERSION}\"\ncontract = \"{HOST_CONTRACT}\"\nadapter = \"{id}\"\ncapabilities = [\"saves\"]\n"
        )
    };
    write_package(&roots.bundled, "seventh-game", &manifest("seventh-game"));
    fs::write(
        roots.bundled.join("seventh-game").join("saves.toml"),
        "[saves]\ndocuments_folders = [[\"Studio\", \"Seventh\"]]\nlocal_app_data_folder = [\"Studio\", \"SeventhGame\"]\nsteam_app_id = \"123456\"\nsuffixes = [\".SV7\"]\ndigit_prefixes = [\"slot\"]\nsnapshot_extra_files = [\"profile.dat\"]\nsnapshot_exclude_files = [\"sync.dat\"]\nsnapshot_exclude_patterns = [\"cache*\"]\n",
    )
    .expect("write saves spec");
    write_package(&roots.bundled, "bad-saves", &manifest("bad-saves"));
    fs::write(
        roots.bundled.join("bad-saves").join("saves.toml"),
        "[saves]\nsuffixes = [\"sv7\"]\n",
    )
    .expect("write saves spec");

    let set = load_packages(&roots).expect("load packages");

    let saves = loaded_record(&set, "seventh-game").saves.as_ref().expect("a saves spec");
    assert_eq!(saves.documents_folders, vec![vec!["Studio".to_string(), "Seventh".to_string()]]);
    assert_eq!(
        saves.local_app_data_folder,
        Some(vec!["Studio".to_string(), "SeventhGame".to_string()])
    );
    assert_eq!(saves.steam_app_id.as_deref(), Some("123456"));
    assert!(saves.matches_file_name("seventh_01.sv7"));
    assert!(saves.matches_file_name("Slot07"));
    assert!(!saves.matches_file_name("slot.bak"));
    assert!(!saves.matches_file_name("notes.txt"));
    assert!(saves.is_snapshot_excluded("sync.dat"));
    assert!(saves.is_snapshot_excluded("cache_thumb.png"));
    assert!(!saves.is_snapshot_excluded("profile.dat"));
    match &set
        .records()
        .iter()
        .find(|record| record.id == "bad-saves")
        .expect("bad-saves record")
        .outcome
    {
        PackageOutcome::Rejected { reason } => assert!(reason.contains("sv7"), "{reason}"),
        other => panic!("expected rejection, got {other:?}"),
    }
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn package_store_validates_diagnostics_checks_and_logs()
{
    let root = temp_root("diagnostics");
    let roots = roots_under(&root);
    let manifest = |id: &str| {
        format!(
            "id = \"{id}\"\nversion = \"{TEST_VERSION}\"\ncontract = \"{HOST_CONTRACT}\"\nadapter = \"{id}\"\ncapabilities = [\"diagnostics\"]\n"
        )
    };
    write_package(&roots.bundled, "valid-diagnostics", &manifest("valid-diagnostics"));
    fs::write(
        roots.bundled.join("valid-diagnostics").join("diagnostics.toml"),
        "[[check]]\nid = \"loader\"\nlabel = \"Loader\"\npath = \"loader.dll\"\nrequired = true\n\n[[log]]\nid = \"load-error\"\nlabel = \"Load error\"\npath = \"game.log\"\ncontains = \"failed\"\nseverity = \"error\"\n",
    )
    .expect("write diagnostics spec");
    write_package(&roots.bundled, "bad-diagnostics", &manifest("bad-diagnostics"));
    fs::write(
        roots.bundled.join("bad-diagnostics").join("diagnostics.toml"),
        "[[log]]\nid = \"load-error\"\nlabel = \"Load error\"\npath = \"game.log\"\ncontains = \"failed\"\nseverity = \"fatal\"\n",
    )
    .expect("write diagnostics spec");

    let set = load_packages(&roots).expect("load packages");

    let diagnostics = loaded_record(&set, "valid-diagnostics")
        .diagnostics
        .as_ref()
        .expect("a diagnostics spec");
    assert_eq!(diagnostics.checks.len(), 1);
    assert_eq!(diagnostics.logs.len(), 1);
    assert_eq!(
        diagnostics.logs.first().expect("a log rule").severity,
        crate::model::Severity::Error
    );
    match &set
        .records()
        .iter()
        .find(|record| record.id == "bad-diagnostics")
        .expect("bad-diagnostics record")
        .outcome
    {
        PackageOutcome::Rejected { reason } => assert!(reason.contains("fatal"), "{reason}"),
        other => panic!("expected rejection, got {other:?}"),
    }
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn package_store_validates_external_codec_declarations()
{
    let root = temp_root("codecs");
    let roots = roots_under(&root);
    let manifest = |id: &str| {
        format!(
            "id = \"{id}\"\nversion = \"{TEST_VERSION}\"\ncontract = \"{HOST_CONTRACT}\"\nadapter = \"{id}\"\ncapabilities = [\"codecs\"]\n"
        )
    };
    write_package(&roots.bundled, "valid-codec", &manifest("valid-codec"));
    let codec_dir = roots.bundled.join("valid-codec").join("codecs");
    fs::create_dir_all(&codec_dir).expect("create codec directory");
    fs::write(codec_dir.join("seventh-save.wasm"), b"\0asm\x01\0\0\0").expect("write module");
    fs::write(
        roots.bundled.join("valid-codec").join("codecs.toml"),
        "[[codec]]\nid = \"seventh.save\"\nmodule = \"codecs/seventh-save.wasm\"\ncontract = \"1.0\"\n",
    )
    .expect("write codec manifest");
    write_package(&roots.bundled, "bad-codec", &manifest("bad-codec"));
    fs::write(
        roots.bundled.join("bad-codec").join("codecs.toml"),
        "[[codec]]\nid = \"seventh.save\"\nmodule = \"codecs/missing.wasm\"\ncontract = \"1.0\"\n",
    )
    .expect("write codec manifest");
    write_package(&roots.bundled, "future-codec", &manifest("future-codec"));
    let future_dir = roots.bundled.join("future-codec").join("codecs");
    fs::create_dir_all(&future_dir).expect("create codec directory");
    fs::write(future_dir.join("future.wasm"), b"\0asm\x01\0\0\0").expect("write module");
    let invalid_root = temp_root("codecs-invalid");
    let invalid_roots = roots_under(&invalid_root);
    write_package(&invalid_roots.bundled, "binary-codec", &manifest("binary-codec"));
    let invalid_dir = invalid_roots.bundled.join("binary-codec").join("codecs");
    fs::create_dir_all(&invalid_dir).expect("create codec directory");
    fs::write(invalid_dir.join("binary.wasm"), b"not wasm").expect("write module");
    fs::write(
        invalid_roots.bundled.join("binary-codec").join("codecs.toml"),
        "[[codec]]\nid = \"binary.save\"\nmodule = \"codecs/binary.wasm\"\ncontract = \"1.0\"\n",
    )
    .expect("write codec manifest");
    let invalid_set = load_packages(&invalid_roots).expect("load packages");
    match &invalid_set
        .records()
        .iter()
        .find(|record| record.id == "binary-codec")
        .expect("binary-codec record")
        .outcome
    {
        PackageOutcome::Rejected { reason } => assert!(reason.contains("WebAssembly"), "{reason}"),
        other => panic!("expected rejection, got {other:?}"),
    }
    fs::remove_dir_all(&invalid_root).expect("remove test root");
    fs::write(
        roots.bundled.join("future-codec").join("codecs.toml"),
        "[[codec]]\nid = \"future.save\"\nmodule = \"codecs/future.wasm\"\ncontract = \"2.0\"\n",
    )
    .expect("write codec manifest");

    let set = load_packages(&roots).expect("load packages");

    let codecs = loaded_record(&set, "valid-codec").codecs.as_ref().expect("a codecs spec");
    let codec = codecs.codecs.first().expect("a codec");
    assert_eq!(codec.id.as_str(), "seventh.save");
    assert_eq!(codec.module, "codecs/seventh-save.wasm");
    assert_eq!(codec.contract, EXTERNAL_CODEC_CONTRACT);
    match &set
        .records()
        .iter()
        .find(|record| record.id == "bad-codec")
        .expect("bad-codec record")
        .outcome
    {
        PackageOutcome::Rejected { reason } => assert!(reason.contains("missing.wasm"), "{reason}"),
        other => panic!("expected rejection, got {other:?}"),
    }
    match &set
        .records()
        .iter()
        .find(|record| record.id == "future-codec")
        .expect("future-codec record")
        .outcome
    {
        PackageOutcome::Rejected { reason } => assert!(reason.contains("2.0"), "{reason}"),
        other => panic!("expected rejection, got {other:?}"),
    }
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn package_store_parses_declared_plugin_modules()
{
    let root = temp_root("plugins");
    let roots = roots_under(&root);
    write_package(
        &roots.bundled,
        "validator",
        &format!(
            "id = \"validator\"\nversion = \"{TEST_VERSION}\"\ncontract = \"{HOST_CONTRACT}\"\nadapter = \"validator\"\ncapabilities = [\"plugins\"]\n"
        ),
    );
    let plugin_dir = roots.bundled.join("validator").join("plugins");
    fs::create_dir_all(&plugin_dir).expect("create plugin directory");
    fs::write(plugin_dir.join("validator.wasm"), b"\0asm\x01\0\0\0").expect("write plugin module");
    fs::write(
        roots.bundled.join("validator").join("plugins.toml"),
        "[[plugin]]\nid = \"seventh.validator\"\nmodule = \"plugins/validator.wasm\"\ncontract = \"1.0\"\noperations = [\"validate_proposal\"]\n",
    )
    .expect("write plugin manifest");
    write_package(
        &roots.bundled,
        "future-plugin",
        &format!(
            "id = \"future-plugin\"\nversion = \"{TEST_VERSION}\"\ncontract = \"{HOST_CONTRACT}\"\nadapter = \"future-plugin\"\ncapabilities = [\"plugins\"]\n"
        ),
    );
    let future_dir = roots.bundled.join("future-plugin").join("plugins");
    fs::create_dir_all(&future_dir).expect("create future plugin directory");
    fs::write(future_dir.join("future.wasm"), b"\0asm\x01\0\0\0").expect("write plugin module");
    fs::write(
        roots.bundled.join("future-plugin").join("plugins.toml"),
        "[[plugin]]\nid = \"seventh.future\"\nmodule = \"plugins/future.wasm\"\ncontract = \"2.0\"\noperations = [\"validate_proposal\"]\n",
    )
    .expect("write future plugin manifest");
    let set = load_packages(&roots).expect("load packages");
    let plugins = loaded_record(&set, "validator")
        .plugins
        .as_ref()
        .expect("a plugins spec");
    let plugin = plugins.plugins.first().expect("a plugin");
    assert_eq!(plugin.id.as_str(), "seventh.validator");
    assert_eq!(plugin.contract, EXTERNAL_PLUGIN_CONTRACT);
    assert_eq!(plugin.operations, vec!["validate_proposal".to_string()]);
    assert!(plugin.module_path.is_file());
    match &set
        .records()
        .iter()
        .find(|record| record.id == "future-plugin")
        .expect("future-plugin record")
        .outcome
    {
        PackageOutcome::Rejected { reason } => assert!(reason.contains("2.0"), "{reason}"),
        other => panic!("expected rejection, got {other:?}"),
    }
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn bundled_repository_packages_load_with_their_adopt_policy()
{
    let scratch = temp_root("bundled");
    let roots = PackageRoots {
        configured: Vec::new(),
        installed: scratch.join("installed"),
        bundled: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages"),
    };

    let set = load_packages(&roots).expect("load repository packages");

    let mut game_packages = 0;
    for record in set.records()
    {
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            panic!("bundled package {} did not load: {:?}", record.id, record.outcome);
        };
        if package.is_compiled_adapter()
        {
            game_packages += 1;
            assert!(package.adopt.is_some(), "{} declares an adopt policy", record.id);
        }
    }
    assert_eq!(game_packages, 6);
    assert!(
        set.records().len() > game_packages,
        "shared dependency packages are loaded beside the game packages"
    );
    fs::remove_dir_all(&scratch).expect("remove test root");
}

#[test]
fn resolved_packages_compose_capability_data_from_dependencies()
{
    let root = temp_root("compose");
    let roots = roots_under(&root);
    let write = |package: &str, file: &str, text: &str| {
        let directory = roots.bundled.join(package);
        fs::create_dir_all(&directory).expect("create package directory");
        fs::write(directory.join(file), text).expect("write package file");
    };
    write(
        "shared-rules",
        PACKAGE_MANIFEST_NAME,
        "id = \"shared-rules\"\nversion = \"0.1.0\"\ncontract = \"1.0-draft\"\nadapter = \"shared-rules\"\ncapabilities = [\"game\", \"readme\", \"bootstrap\", \"diagnostics\", \"adopt\", \"components\", \"variants\", \"codecs\", \"deployment\", \"conflicts\", \"load-order\"]\ndepends = []\n",
    );
    write(
        "shared-rules",
        "game.toml",
        "[game]\nname = \"Shared Runtime\"\n\n[integrations]\nnexus = \"shared-nexus\"\n",
    );
    write(
        "shared-rules",
        "readme.toml",
        "[loader]\nnames = [\"shared loader\"]\nveto_phrases = [\"veto shared\"]\nfree_phrases = [\"free shared\"]\n",
    );
    write(
        "shared-rules",
        "bootstrap.toml",
        "[[check]]\nid = \"shared-check\"\nlabel = \"Shared check\"\npath = \"shared.dll\"\nrequired = false\n",
    );
    write(
        "shared-rules",
        "diagnostics.toml",
        "[[check]]\nid = \"shared-diag\"\nlabel = \"Shared diag\"\npath = \"shared.dll\"\nrequired = false\n\n[[log]]\nid = \"shared-log\"\nlabel = \"Shared log\"\npath = \"shared.log\"\ncontains = \"failed\"\nseverity = \"warning\"\n\n[[runtime_log]]\npath = \"shared.log\"\nlines = 10\n",
    );
    write(
        "shared-rules",
        "adopt.toml",
        "[adopt]\nstyle = \"loose\"\nfolders = [\"sharedfolder\"]\n\n[[adopt.bootstrap]]\nlabel = \"Shared file\"\npath = \"shared.dll\"\n",
    );
    write(
        "shared-rules",
        "components.toml",
        "[[component]]\nid = \"shared-comp\"\nsuffixes = [\".shc\"]\n",
    );
    write(
        "shared-rules",
        "variants.toml",
        "[[variant]]\nid = \"shared-variant\"\ndisplay_name = \"Shared Variant\"\nexecutables = [\"shared.exe\"]\n",
    );
    write(
        "shared-rules",
        "codecs.toml",
        "[[codec]]\nid = \"shared.codec\"\nmodule = \"shared.wasm\"\ncontract = \"1.0\"\n",
    );
    write("shared-rules", "shared.wasm", "\0asm\x01\0\0\0");
    write("shared-rules", "deployment.toml", "[deployment]\nstrategy = \"copy\"\n");
    write("shared-rules", "conflicts.toml", "[conflicts]\nstrategy = \"modloader-virtual\"\n");
    write("shared-rules", "load-order.toml", "[load_order]\nstrategy = \"none\"\n");

    write(
        "composed-game",
        PACKAGE_MANIFEST_NAME,
        "id = \"composed-game\"\nversion = \"0.1.0\"\ncontract = \"1.0-draft\"\nadapter = \"composed-game\"\ncapabilities = [\"discovery\", \"game\", \"readme\", \"bootstrap\", \"diagnostics\", \"adopt\", \"components\", \"variants\", \"codecs\", \"deployment\", \"conflicts\", \"load-order\"]\ndepends = [\"shared-rules\"]\n",
    );
    write("composed-game", "discovery.toml", "[discovery]\nexecutables = [\"Composed.exe\"]\n");
    write("composed-game", "game.toml", "[game]\nname = \"Composed Game\"\n");
    write("composed-game", "readme.toml", "[loader]\nnames = [\"own loader\"]\n");
    write(
        "composed-game",
        "bootstrap.toml",
        "[[check]]\nid = \"own-check\"\nlabel = \"Own check\"\npath = \"Composed.exe\"\nrequired = true\n",
    );
    write(
        "composed-game",
        "diagnostics.toml",
        "[[check]]\nid = \"own-diag\"\nlabel = \"Own diag\"\npath = \"Composed.exe\"\nrequired = false\n\n[[log]]\nid = \"own-log\"\nlabel = \"Own log\"\npath = \"own.log\"\ncontains = \"failed\"\nseverity = \"warning\"\n\n[[runtime_log]]\npath = \"own.log\"\nlines = 5\n",
    );
    write(
        "composed-game",
        "adopt.toml",
        "[adopt]\nstyle = \"mods-tree\"\nfolders = [\"mods\"]\n",
    );
    write(
        "composed-game",
        "components.toml",
        "[[component]]\nid = \"own-comp\"\nsuffixes = [\".own\"]\n",
    );
    write(
        "composed-game",
        "variants.toml",
        "[[variant]]\nid = \"own-variant\"\ndisplay_name = \"Own Variant\"\nexecutables = [\"Composed.exe\"]\n",
    );
    write(
        "composed-game",
        "codecs.toml",
        "[[codec]]\nid = \"own.codec\"\nmodule = \"own.wasm\"\ncontract = \"1.0\"\n",
    );
    write("composed-game", "own.wasm", "\0asm\x01\0\0\0");
    write("composed-game", "deployment.toml", "[deployment]\nstrategy = \"copy\"\n");
    write("composed-game", "conflicts.toml", "[conflicts]\nstrategy = \"path\"\n");
    write("composed-game", "load-order.toml", "[load_order]\nstrategy = \"alphabetical\"\n");

    let set = load_packages(&roots).expect("load packages");
    let resolved = set.resolved("composed-game").expect("resolved package");
    let metadata = resolved.metadata.as_ref().expect("metadata");
    assert_eq!(metadata.name.as_deref(), Some("Composed Game"));
    assert_eq!(metadata.nexus.as_deref(), Some("shared-nexus"));
    let readme = resolved.readme.as_ref().expect("readme");
    assert_eq!(readme.loader_names, vec!["own loader", "shared loader"]);
    let bootstrap = resolved.bootstrap.as_ref().expect("bootstrap");
    let bootstrap_ids: Vec<&str> = bootstrap.checks.iter().map(|item| item.id.as_str()).collect();
    assert_eq!(bootstrap_ids, vec!["own-check", "shared-check"]);
    let diagnostics = resolved.diagnostics.as_ref().expect("diagnostics");
    assert_eq!(diagnostics.checks.len(), 2);
    assert_eq!(diagnostics.logs.len(), 2);
    assert_eq!(diagnostics.runtime_logs.len(), 2);
    let adopt = resolved.adopt.as_ref().expect("adopt");
    assert_eq!(adopt.style, Some(AdoptStyle::ModsTree));
    assert_eq!(adopt.folders, vec!["mods", "sharedfolder"]);
    assert_eq!(adopt.bootstrap.len(), 1);
    assert_eq!(resolved.components.as_ref().expect("components").rules.len(), 2);
    assert_eq!(resolved.variants.as_ref().expect("variants").variants.len(), 2);
    assert_eq!(resolved.codecs.as_ref().expect("codecs").codecs.len(), 2);
    assert_eq!(
        resolved.deployment.as_ref().expect("deployment").strategy,
        crate::game::DeploymentStrategy::Copy
    );
    assert_eq!(
        resolved.conflicts.as_ref().expect("conflicts").strategy,
        crate::game::ConflictStrategy::Path
    );
    assert_eq!(
        resolved.load_order.as_ref().expect("load order").strategy,
        crate::game::LoadOrderStrategy::AsiAlpha
    );
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn bundled_package_dependencies_only_target_shared_packages_with_version_ranges()
{
    let scratch = temp_root("boundaries");
    let roots = PackageRoots {
        configured: Vec::new(),
        installed: scratch.join("installed"),
        bundled: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages"),
    };
    let set = load_packages(&roots).expect("load repository packages");
    for record in set.records()
    {
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            panic!("bundled package {} did not load: {:?}", record.id, record.outcome);
        };
        if !package.is_compiled_adapter()
        {
            assert!(
                package
                    .discovery
                    .as_ref()
                    .is_none_or(|discovery| discovery.executables.is_empty()),
                "shared package `{}` must not claim a game root with discovery executables",
                record.id
            );
        }
        else
        {
            let resolved = set.resolved(&record.id).expect("game package resolves");
            let discovery = resolved
                .discovery
                .as_ref()
                .expect("game package keeps its discovery data");
            assert!(
                discovery
                    .loaders
                    .iter()
                    .any(|name| name.eq_ignore_ascii_case("dinput8.dll")),
                "game package `{}` inherits the shared runtime loaders",
                record.id
            );
        }
        for text in &package.depends
        {
            let tokens: Vec<&str> = text.split_whitespace().collect();
            assert_eq!(
                tokens.len(),
                3,
                "package `{}` dependency `{text}` must carry an explicit version range",
                record.id
            );
            assert!(
                matches!(tokens[1], ">=" | ">" | "<=" | "<" | "="),
                "package `{}` dependency `{text}` has an unknown version operator",
                record.id
            );
            let target = set
                .records()
                .iter()
                .find(|candidate| candidate.id == tokens[0])
                .unwrap_or_else(|| panic!("package `{}` dependency `{}` is missing", record.id, tokens[0]));
            let PackageOutcome::Loaded(target_package) = &target.outcome else
            {
                panic!("dependency `{}` did not load", tokens[0]);
            };
            assert!(
                !target_package.is_compiled_adapter(),
                "package `{}` depends on game package `{}`; game packages may depend only on shared engine/developer packages",
                record.id,
                tokens[0]
            );
        }
    }
    fs::remove_dir_all(&scratch).expect("remove test root");
}

#[test]
fn bundled_runtime_loader_package_matches_compiled_loader_names()
{
    let scratch = temp_root("runtime-loaders");
    let roots = PackageRoots {
        configured: Vec::new(),
        installed: scratch.join("installed"),
        bundled: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages"),
    };
    let set = load_packages(&roots).expect("load repository packages");
    let package = loaded_record(&set, "runtime-loaders");
    let discovery = package.discovery.as_ref().expect("runtime-loaders declares discovery");
    let mut declared: Vec<String> = discovery
        .loaders
        .iter()
        .map(|name| name.to_ascii_lowercase())
        .collect();
    declared.sort();
    declared.dedup();
    let mut expected: Vec<String> = [
        "modloader.asi",
        "vorbisfile.dll",
        "vorbishooked.dll",
        "dinput8.dll",
        "dinput.dll",
        "dxwrapper.dll",
        "dsound.dll",
        "version.dll",
        "winmm.dll",
        "d3d8.dll",
        "d3d9.dll",
        "vulkan.dll",
        "d3d11.dll",
        "dxgi.dll",
        "ddraw.dll",
        "binkw32.dll",
        "bink2w64.dll",
        "msacm32.dll",
        "mss32.dll",
        "xliveless.dll",
        "xlive.dll",
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    expected.sort();
    expected.dedup();
    assert_eq!(declared, expected);
    fs::remove_dir_all(&scratch).expect("remove test root");
}

#[test]
fn package_store_returns_an_empty_set_when_roots_are_missing()
{
    let root = temp_root("empty");
    let roots = roots_under(&root);

    let set = load_packages(&roots).expect("load packages");

    assert_eq!(set.records().len(), 0);
    assert!(set.find(&GameId::parse(ADAPTER_SA).expect("game id")).is_none());
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn package_store_configured_root_shadows_installed_and_bundled()
{
    let root = temp_root("configured");
    let mut roots = roots_under(&root);
    let configured = root.join("configured");
    roots.configured = vec![configured.clone()];
    let adapter = ADAPTER_SA;
    write_manifest_package(&roots.bundled, "alpha", adapter, HOST_CONTRACT);
    write_manifest_package(&roots.installed, "alpha", adapter, HOST_CONTRACT);
    let configured_manifest = format!(
        "id = \"alpha\"\nversion = \"2.0.0\"\ncontract = \"{HOST_CONTRACT}\"\nadapter = \"{adapter}\"\ncapabilities = [\"save-layout\"]\n"
    );
    write_package(&configured, "alpha", &configured_manifest);

    let set = load_packages(&roots).expect("load packages");
    let record = set.records().first().expect("alpha record");
    assert_eq!(record.source, PackageSourceKind::Configured);
    assert_eq!(record.source_root, configured);
    assert_eq!(loaded_record(&set, "alpha").version, "2.0.0");
    let shadow_sources: Vec<PackageSourceKind> =
        record.shadows.iter().map(|shadow| shadow.source).collect();
    assert_eq!(shadow_sources, vec![PackageSourceKind::Installed, PackageSourceKind::Bundled]);
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn package_store_requires_capabilities_to_match_files_exactly()
{
    let root = temp_root("capabilities");
    let roots = roots_under(&root);
    let adapter = ADAPTER_SA;
    let missing_file = format!(
        "id = \"missing-file\"\nversion = \"{TEST_VERSION}\"\ncontract = \"{HOST_CONTRACT}\"\nadapter = \"{adapter}\"\ncapabilities = [\"progress\"]\n"
    );
    let missing_dir = roots.bundled.join("missing-file");
    fs::create_dir_all(&missing_dir).expect("create missing-file directory");
    fs::write(missing_dir.join(PACKAGE_MANIFEST_NAME), &missing_file)
        .expect("write missing-file manifest");
    let extra = format!(
        "id = \"extra\"\nversion = \"{TEST_VERSION}\"\ncontract = \"{HOST_CONTRACT}\"\nadapter = \"{adapter}\"\ncapabilities = []\n"
    );
    write_package(&roots.bundled, "extra", &extra);
    fs::write(roots.bundled.join("extra").join("world-map.toml"), "").expect("write map file");
    let unknown = format!(
        "id = \"unknown\"\nversion = \"{TEST_VERSION}\"\ncontract = \"{HOST_CONTRACT}\"\nadapter = \"{adapter}\"\ncapabilities = [\"radar\"]\n"
    );
    write_package(&roots.bundled, "unknown", &unknown);
    let extension = format!(
        "id = \"extension\"\nversion = \"{TEST_VERSION}\"\ncontract = \"{HOST_CONTRACT}\"\nadapter = \"{adapter}\"\ncapabilities = [\"radar\", \"telemetry\"]\n"
    );
    write_package(&roots.bundled, "extension", &extension);
    fs::write(
        roots.bundled.join("extension").join("radar.toml"),
        "range = 512\n",
    )
    .expect("write extension toml capability");
    fs::write(
        roots.bundled.join("extension").join("telemetry.json"),
        "{\"enabled\": true}\n",
    )
    .expect("write extension json capability");
    let broken = format!(
        "id = \"broken\"\nversion = \"{TEST_VERSION}\"\ncontract = \"{HOST_CONTRACT}\"\nadapter = \"{adapter}\"\ncapabilities = [\"radar\"]\n"
    );
    write_package(&roots.bundled, "broken", &broken);
    fs::write(roots.bundled.join("broken").join("radar.toml"), "not = [valid")
        .expect("write invalid extension capability");
    let unowned_manifest = format!(
        "id = \"unowned\"\nversion = \"{TEST_VERSION}\"\ncontract = \"{HOST_CONTRACT}\"\nadapter = \"{adapter}\"\ncapabilities = []\n"
    );
    write_package(&roots.bundled, "unowned", &unowned_manifest);
    fs::write(roots.bundled.join("unowned").join("stray.toml"), "value = 1\n")
        .expect("write unowned capability file");

    let set = load_packages(&roots).expect("load packages");
    let mut reasons = BTreeMap::new();
    for record in set.records()
    {
        if record.id == "extension"
        {
            continue;
        }
        let PackageOutcome::Rejected { reason } = &record.outcome else
        {
            panic!("{} should be rejected", record.id);
        };
        reasons.insert(record.id.clone(), reason.clone());
    }
    let loaded = loaded_record(&set, "extension");
    assert!(loaded.capabilities.iter().any(|capability| capability.as_str() == "radar"));
    assert!(loaded.capabilities.iter().any(|capability| capability.as_str() == "telemetry"));
    assert_eq!(
        loaded
            .extension_capabilities
            .get(&CapabilityId::parse("radar").expect("capability id"))
            .map(String::as_str),
        Some("radar.toml")
    );
    assert_eq!(
        loaded
            .extension_capabilities
            .get(&CapabilityId::parse("telemetry").expect("capability id"))
            .map(String::as_str),
        Some("telemetry.json")
    );
    assert!(reasons.get("missing-file").expect("reason").contains("has no `progress.toml`"));
    assert!(reasons.get("extra").expect("reason").contains("not listed"));
    assert!(reasons.get("unknown").expect("reason").contains("radar.toml"));
    assert!(reasons.get("broken").expect("reason").contains("not valid TOML"));
    assert!(reasons.get("unowned").expect("reason").contains("stray.toml"));
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn bundled_packages_load_from_a_configured_root_without_the_bundled_root()
{
    let root = temp_root("configured-only");
    let packages = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages");
    let set = load_packages(&PackageRoots {
        configured: vec![packages],
        installed: root.join("installed"),
        bundled: root.join("bundled"),
    })
    .expect("load bundled packages from a configured root");
    let mut loaded = 0usize;
    let mut adapter_packages = 0usize;
    for record in set.records()
    {
        assert_eq!(
            record.source,
            PackageSourceKind::Configured,
            "{} came from the configured root",
            record.id
        );
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            panic!("{} failed to load from a configured root: {:?}", record.id, record.outcome);
        };
        if package.is_compiled_adapter()
        {
            adapter_packages = adapter_packages.saturating_add(1);
        }
        assert!(
            set.resolved(&record.id).is_some(),
            "{} resolves its dependency composition",
            record.id
        );
        loaded = loaded.saturating_add(1);
    }
    assert!(
        adapter_packages >= 6,
        "every bundled adapter package loads from a configured root"
    );
    assert_eq!(set.dependency_order().len(), loaded);
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn cargo_test_package_environment_exposes_the_bundled_packages()
{
    let configured = env::var_os("SA_MOD_MANAGER_PACKAGE_ROOTS")
        .expect("cargo [env] provides the repository package root for test runs");
    let configured = PathBuf::from(configured);
    assert!(
        configured.is_absolute(),
        "the relative cargo env path resolves to an absolute root: {}",
        configured.display()
    );
    let roots = platform_package_roots().expect("platform package roots");
    let set = load_packages(&roots).expect("load packages from cargo roots");
    assert!(
        set.records()
            .iter()
            .any(|record| matches!(&record.outcome, PackageOutcome::Loaded(_))),
        "the cargo package root provides loaded bundled packages"
    );
}
