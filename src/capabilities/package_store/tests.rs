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
    let first_adapter = GameAdapterId::GtaSa.as_str();
    let second_adapter = GameAdapterId::GtaIv.as_str();
    write_manifest_package(&roots.bundled, "alpha", first_adapter, HOST_CONTRACT);
    write_manifest_package(&roots.bundled, "zeta", first_adapter, HOST_CONTRACT);
    let replacement = format!(
        "id = \"zeta\"\nversion = \"9.0.0\"\ncontract = \"{HOST_CONTRACT}\"\nadapter = \"{second_adapter}\"\ncapabilities = [\"progress\"]\n"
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
        vec!["progress".to_string()]
    );
    assert_eq!(
        set.find(GameAdapterId::GtaSa).map(|record| record.id.as_str()),
        Some("alpha")
    );
    assert_eq!(
        set.find(GameAdapterId::GtaIv).map(|record| record.id.as_str()),
        Some("zeta")
    );
    assert!(set.find(GameAdapterId::GtaV).is_none());
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn package_store_content_identity_is_the_tree_digest_and_changes_with_content()
{
    let root = temp_root("identity");
    let roots = roots_under(&root);
    let adapter = GameAdapterId::GtaSa.as_str();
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
    let adapter = GameAdapterId::GtaSa.as_str();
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
    let adapter = GameAdapterId::GtaSa.as_str();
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
    let adapter = GameAdapterId::GtaSa.as_str();
    fs::create_dir_all(roots.bundled.join("missing-manifest")).expect("create directory");
    write_package(&roots.bundled, "invalid-toml", "not = [valid");
    write_manifest_package(&roots.bundled, "bad-contract", adapter, "banana");
    write_manifest_package(&roots.bundled, "bad-adapter", "not-an-adapter", HOST_CONTRACT);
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
    assert!(reasons.get("bad-adapter").expect("reason").contains("not-an-adapter"));
    assert!(reasons.get("wrong-id").expect("reason").contains("does not match"));
    assert!(reasons.get("bad-capabilities").expect("reason").contains("array of strings"));
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn package_store_returns_an_empty_set_when_roots_are_missing()
{
    let root = temp_root("empty");
    let roots = roots_under(&root);

    let set = load_packages(&roots).expect("load packages");

    assert_eq!(set.records().len(), 0);
    assert!(set.find(GameAdapterId::GtaSa).is_none());
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn package_store_configured_root_shadows_installed_and_bundled()
{
    let root = temp_root("configured");
    let mut roots = roots_under(&root);
    let configured = root.join("configured");
    roots.configured = vec![configured.clone()];
    let adapter = GameAdapterId::GtaSa.as_str();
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
    let adapter = GameAdapterId::GtaSa.as_str();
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

    let set = load_packages(&roots).expect("load packages");
    let mut reasons = BTreeMap::new();
    for record in set.records()
    {
        let PackageOutcome::Rejected { reason } = &record.outcome else
        {
            panic!("{} should be rejected", record.id);
        };
        reasons.insert(record.id.clone(), reason.clone());
    }
    assert!(reasons.get("missing-file").expect("reason").contains("has no `progress.toml`"));
    assert!(reasons.get("extra").expect("reason").contains("not listed"));
    assert!(reasons.get("unknown").expect("reason").contains("unknown capability"));
    fs::remove_dir_all(&root).expect("remove test root");
}
