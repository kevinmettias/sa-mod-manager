use super::*;
use super::fetch::{download_destination, normalize_hash};
use super::user_catalog::dependency_catalog_with;

#[test]
fn two_dependencies_never_download_to_one_file()
{
    // Every fetch landed in one downloads/ folder under the URL's last
    // segment, so two dependencies released as `release.zip` (or whose
    // URLs end in `/`) shared one file: fetching the second replaced the
    // first, and the path printed for the first now held the second.
    let root = Path::new("C:/game");
    let cleo = download_destination(root, "https://example.org/cleo/releases/release.zip", "cleo");
    let loader = download_destination(root, "https://example.org/loader/releases/release.zip?x=1", "modloader");
    assert_ne!(cleo, loader, "each dependency has its own file");
    assert!(cleo.ends_with("release.zip"), "the file keeps its released name: {}", cleo.display());
    let bare = download_destination(root, "https://example.org/get/", "pedfuncs");
    assert_ne!(bare, download_destination(root, "https://example.org/other/", "silentpatch"));
    assert!(
        bare.file_name().is_some_and(|name| name.to_string_lossy().contains("pedfuncs")),
        "a URL naming no file falls back to the dependency's id: {}",
        bare.display()
    );
}

#[test]
fn builtin_catalog_ids_are_unique_and_detection_only()
{
    let catalog = builtin_dependencies();
    let mut ids: Vec<&str> = catalog.iter().map(|item| item.id.as_str()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), catalog.len());
    assert!(catalog.iter().all(|item| item.url.is_none()));
    assert!(catalog.iter().any(|item| item.id == "pedfuncs"));
}

#[test]
fn status_detects_root_files_and_folders()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-deps-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(root.join("CLEO")).expect("create fixture");
    fs::write(root.join("PedFuncs.asi"), b"x").expect("write fixture");
    assert!(
        collect_dependency_status(&root).is_empty(),
        "a folder no game is detected in has the dependencies of no game"
    );
    fs::write(root.join("gta_sa.exe"), b"x").expect("write fixture");
    let statuses = collect_dependency_status(&root);
    let by_id = |id: &str| {
        statuses
            .iter()
            .find(|status| status.id == id)
            .expect("catalog id is listed")
    };
    assert!(by_id("pedfuncs").found);
    assert!(by_id("cleo-plus").found);
    assert!(!by_id("skygfx").found);
    assert!(!by_id("pedfuncs").has_source);
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn user_catalog_merges_by_id_and_supplies_source()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-depcatalog-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("create fixture");
    let path = root.join("dependencies.json");
    fs::write(
        &path,
        r#"{"version":1,"dependencies":[{"id":"pedfuncs","name":"PedFuncs","detect":{"files":["PedFuncs.asi"],"folders":[]},"source":{"url":"https://example.invalid/pedfuncs.zip","sha256":"abc"},"required_by":["custom"]}]}"#,
    )
    .expect("write fixture");
    let catalog = dependency_catalog_with(Some(&path));
    let pedfuncs = catalog
        .iter()
        .find(|item| item.id == "pedfuncs")
        .expect("pedfuncs is listed");
    assert_eq!(pedfuncs.url.as_deref(), Some("https://example.invalid/pedfuncs.zip"));
    assert_eq!(pedfuncs.sha256.as_deref(), Some("abc"));
    assert_eq!(pedfuncs.required_by, vec!["custom".to_string()]);
    // An unlisted builtin remains untouched.
    assert!(catalog.iter().any(|item| item.id == "cleo-plus"));
    fs::remove_dir_all(&root).expect("remove fixture");
}


#[test]
fn a_user_entry_that_adds_a_source_keeps_the_builtin_detection()
{
    // A user catalog entry is meant to replace the fields it supplies.
    // One that only added a fetch source replaced the whole entry: the
    // dependency lost its detection files, so a mod requiring it stayed
    // blocked after it was installed, and an optional one became
    // required.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-depcatalog-source-only-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("create fixture");
    let path = root.join("dependencies.json");
    fs::write(
        &path,
        r#"{"version":1,"dependencies":[{"id":"pedfuncs","source":{"url":"https://example.invalid/pedfuncs.zip"}},{"id":"earshot","source":{"url":"https://example.invalid/earshot.zip"}}]}"#,
    )
    .expect("write fixture");
    let builtins = builtin_dependencies();

    let catalog = dependency_catalog_with(Some(&path));

    for id in a_user_entry_that_adds_a_source_keeps_the_builtin_detection_cases()
    {
        let builtin = builtins.iter().find(|item| item.id == id).expect("a built-in entry");
        let merged = catalog
            .iter()
            .find(|item| item.id == id)
            .fixture("the catalog lists every built-in dependency");
        assert_eq!(merged.files, builtin.files, "{id} keeps its detection files");
        assert_eq!(merged.folders, builtin.folders, "{id} keeps its detection folders");
        assert_eq!(merged.optional, builtin.optional, "{id} keeps whether it is optional");
        assert_eq!(merged.name, builtin.name, "{id} keeps its name");
        assert!(merged.url.is_some(), "{id} gains the source");
    }
    fs::remove_dir_all(&root).expect("remove fixture");
}


/// Cases for `a_user_entry_that_adds_a_source_keeps_the_builtin_detection`, declared apart from the logic that reads them.
fn a_user_entry_that_adds_a_source_keeps_the_builtin_detection_cases() -> Vec<&'static str>
{
    return vec!["pedfuncs", "earshot"];
}
#[test]
fn catalog_template_lists_detection_entries_with_empty_sources()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-deptemplate-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("create fixture");
    let path = root.join("dependencies.json");
    write_catalog_template(&path).expect("template writes");
    let value: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(&path).expect("read template"),
    )
    .expect("template is valid json");
    let entries = value
        .get("dependencies")
        .and_then(serde_json::Value::as_array)
        .expect("dependencies array");
    assert_eq!(entries.len(), builtin_dependencies().len());
    assert!(entries.iter().all(|entry| {
        entry
            .get("source")
            .and_then(|source| source.get("url"))
            .map(serde_json::Value::is_null)
            .unwrap_or(false)
    }));
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn fetch_refuses_unsafe_inputs_before_any_network_access()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-fetchguard-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("create fixture");

    let non_https = fetch_dependency(&root, "pedfuncs", DependencyFetch {
    confirmed: true,
    allow_unverified: false,
    url_override: Some("http://x/y.zip"),
    sha_override: None,
})
        .expect_err("http refused")
        .to_string();
    assert!(non_https.contains("non-HTTPS"));

    let unpinned = fetch_dependency(&root, "pedfuncs", DependencyFetch {
    confirmed: true,
    allow_unverified: false,
    url_override: Some("https://example.invalid/y.zip"),
    sha_override: None,
})
    .expect_err("unpinned refused")
    .to_string();
    assert!(unpinned.contains("--sha256"));

    let unconfirmed = fetch_dependency(&root, "pedfuncs", DependencyFetch {
    confirmed: false,
    allow_unverified: true,
    url_override: Some("https://example.invalid/y.zip"),
    sha_override: None,
})
    .expect_err("unconfirmed refused")
    .to_string();
    assert!(unconfirmed.contains("--yes"));
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn hash_normalization_accepts_bare_and_prefixed()
{
    assert_eq!(normalize_hash("ABCD"), "sha256:abcd");
    assert_eq!(normalize_hash("sha256:ABCD"), "sha256:abcd");
}

#[test]
fn user_catalog_duplicate_ids_are_ignored()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-depcatalog-duplicate-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("create fixture");
    let path = root.join("dependencies.json");
    fs::write(
        &path,
        r#"{"version":1,"dependencies":[{"id":"pedfuncs","source":{"url":"https://example.invalid/one.zip"}},{"id":"pedfuncs","source":{"url":"https://example.invalid/two.zip"}}]}"#,
    )
    .expect("write fixture");
    let catalog = dependency_catalog_with(Some(&path));
    let pedfuncs = catalog
        .iter()
        .find(|item| item.id == "pedfuncs")
        .expect("builtin pedfuncs remains");
    assert_eq!(pedfuncs.url, None);
    assert!(catalog.iter().all(|item| return item.id != "pedfuncs" || item.url.is_none()));
    fs::remove_dir_all(&root).expect("remove fixture");
}
