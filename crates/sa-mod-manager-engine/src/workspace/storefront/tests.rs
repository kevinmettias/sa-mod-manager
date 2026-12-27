//! Tests of the external catalog, release asset selection, provider search parsing and local source browse and install.

use super::*;
use super::download::selected_asset;
use super::external_search::{parse_github_search, parse_nexus_search};

/// Fixture values: the storefront response under judgment is what these name.
const SAMPLE_STARS: u64 = 5;
const SAMPLE_NEW_STARS: u64 = 6;
const SAMPLE_SIZE: u64 = 10;
const SAMPLE_NEXUS_MOD_ID: u64 = 2474;
const SAMPLE_DOWNLOADS: u64 = 123456;
const SAMPLE_SEARCH_LIMIT: usize = 10;
const SAMPLE_GITHUB_STARS: u64 = 42;
const SAMPLE_LARGER_STARS: u64 = 999;
const SAMPLE_ENTRY_COUNT: usize = 2;

#[test]
fn persists_and_merges_external_catalog_entries()
{
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-catalog-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let entry = ExternalPackageEntry {
        provider: "github".to_string(),
        name: "example/mod".to_string(),
        description: Some("mod".to_string()),
        url: "https://github.com/example/mod".to_string(),
        version: None,
        author: None,
        stars: SAMPLE_STARS,
        downloads: 0,
        updated_at: None,
        license: Some("MIT".to_string()),
    };
    save_external_catalog(&root, std::slice::from_ref(&entry)).fixture("save");
    let mut changed = entry.clone();
    changed.stars = SAMPLE_NEW_STARS;
    save_external_catalog(&root, &[changed]).fixture("merge");
    let catalog = read_storefront_catalog(&root).fixture("read");
    assert_eq!(catalog.entries.len(), 1);
    let merged = catalog.entries.first().expect("one merged entry");
    assert_eq!(merged.stars, SAMPLE_NEW_STARS);
    assert_eq!(merged.license.as_deref(), Some("MIT"));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn selects_one_release_asset_or_requires_a_name()
{
    let one = [StorefrontAsset {
        name: "mod.zip".to_string(),
        url: "https://example.invalid/mod.zip".to_string(),
        size: Some(SAMPLE_SIZE),
        sha256: None,
    }];
    assert_eq!(
        selected_asset(&one, None).fixture("only asset").name,
        "mod.zip"
    );
    let many = [
        one[0].clone(),
        StorefrontAsset {
            name: "source.tar.gz".to_string(),
            url: "https://example.invalid/source.tar.gz".to_string(),
            size: None,
            sha256: None,
        },
    ];
    assert!(selected_asset(&many, None).is_err());
    assert_eq!(
        selected_asset(&many, Some("SOURCE.TAR.GZ"))
            .fixture("named asset")
            .name,
        "source.tar.gz"
    );
    let duplicate = [one[0].clone(), one[0].clone()];
    assert!(selected_asset(&duplicate, Some("mod.zip")).is_err());
}

#[test]
fn parses_nexus_search_results()
{
    let value = serde_json::json!([
        {
            "mod_id": SAMPLE_NEXUS_MOD_ID,
            "name": "Mod Loader",
            "summary": "Load mods without replacing files",
            "version": "0.3.7",
            "author": "Link2012",
            "downloads": SAMPLE_DOWNLOADS,
            "updated_time": "2026-12-01T00:00:00Z"
        }
    ]);
    let entries = parse_nexus_search(&value, "gtasanandreas", SAMPLE_SEARCH_LIMIT);
    assert_eq!(entries.len(), 1);
    let entry = entries.first().expect("one Nexus entry");
    assert_eq!(entry.provider, "nexus");
    assert_eq!(entry.version.as_deref(), Some("0.3.7")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
    assert_eq!(entry.downloads, SAMPLE_DOWNLOADS);
    assert!(
        entry
            .url
            .starts_with("https://www.nexusmods.com/gtasanandreas/mods/2474")
    );
}

#[test]
fn parses_external_repository_search_results()
{
    let value = serde_json::json!({
        "items": [
            {
                "full_name": "example/mod",
                "description": "a mod repository",
                "html_url": "https://github.com/example/mod",
                "stargazers_count": SAMPLE_GITHUB_STARS,
                "updated_at": "2026-12-01T00:00:00Z",
                "license": {"spdx_id": "MIT"}
            },
            {
                "full_name": "unsafe/http",
                "html_url": "http://example.invalid/mod",
                "stargazers_count": SAMPLE_LARGER_STARS
            }
        ]
    });
    let entries = parse_github_search(&value, SAMPLE_SEARCH_LIMIT);
    assert_eq!(entries.len(), 1);
    let entry = entries.first().expect("the one https repository");
    assert_eq!(entry.name, "example/mod");
    assert_eq!(entry.stars, SAMPLE_GITHUB_STARS);
    assert_eq!(entry.license.as_deref(), Some("MIT"));
    assert!(entry.url.starts_with("https://"));
}

#[test]
fn browses_a_local_package_source_without_importing()
{
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-storefront-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).fixture("game");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("exe");
    let source = root.join("source");
    let package = source.join("demo");
    fs::create_dir_all(package.join("modloader").join("demo")).fixture("package");
    fs::write(
        package.join("modloader").join("demo").join("demo.txd"),
        b"texture",
    )
    .fixture("payload");
    fs::write(source.join("README.txt"), b"not a package").fixture("readme");

    let report = browse_package_source(&game_root, &source, None).fixture("browse");
    assert_eq!(report.entries.len(), SAMPLE_ENTRY_COUNT);
    assert_eq!(report.installable, 1);
    assert_eq!(report.refused, 1);
    let demo = report
        .entries
        .iter()
        .find(|entry| entry.package_id.as_deref() == Some("demo"))
        .fixture("demo");
    assert_eq!(demo.status, "installable");
    assert!(!demo.already_imported);
    assert!(demo.operations > 0);
    assert!(report.entries.iter().any(|entry| entry.status == "refused"));
    let filtered =
        browse_package_source(&game_root, &source, Some("DEMO")).fixture("query");
    assert_eq!(filtered.entries.len(), 1);
    assert_eq!(filtered.query.as_deref(), Some("demo"));
    assert!(
        fs::read_dir(state_directory(&game_root).join("library"))
            .map(|entries| entries.count())
            .unwrap_or(0)
            == 0,
        "browsing must not import anything"
    );
    let installed =
        install_storefront_package(&game_root, &source, "demo", Some("p"))
            .fixture("install");
    assert!(installed.imported && installed.profile_added);
    let profile = read_profile_json(
        &state_directory(&game_root)
            .join("profiles")
            .join("p.json"),
    )
    .fixture("profile");
    assert!(
        profile
            .mods
            .iter()
            .any(|entry| entry.id == "demo"),
        "the package is added to the requested profile"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_storefront_install_never_takes_over_an_unrelated_mods_id()
{
    // HD.Weapons and HD.Vehicles both derive the id `hd`. A plain import of
    // HD.Vehicles is refused because `hd` belongs to another package, but
    // the storefront passed the id as if the user had chosen it, which
    // skips that check: HD.Vehicles silently replaced HD.Weapons in the
    // library and in every profile using it.
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-storefront-takeover-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).fixture("game");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("exe");
    let write_package = |folder: &Path, file: &str| {
        fs::create_dir_all(folder.join("modloader").join("hd")).fixture("package");
        fs::write(folder.join("modloader").join("hd").join(file), b"x").fixture("payload");
    };
    let weapons = root.join("downloads").join("HD.Weapons");
    write_package(&weapons, "weapon.dff");
    let options = CommandOptions {
        game_root: game_root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    super::super::import::import_package_with_options(
        &weapons,
        &options,
        super::super::import::OptionSelection::DeclaredOnly,
        super::super::import::RootRefresh::Keep,
    )
    .fixture("import HD.Weapons");
    let source = root.join("source");
    write_package(&source.join("HD.Vehicles"), "car.dff");

    let result = install_storefront_package(&game_root, &source, "hd", None);

    assert!(result.is_err(), "the unrelated package is refused");
    let library = state_directory(&game_root).join("library").join("hd").join("source");
    assert!(
        library.join("modloader").join("hd").join("weapon.dff").is_file(),
        "the library keeps HD.Weapons"
    );
    assert!(!library.join("modloader").join("hd").join("car.dff").exists());
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn storefront_catalog_refuses_duplicate_provider_and_url_entries()
{
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-catalog-duplicate-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let entry = ExternalPackageEntry {
        provider: "github".to_string(),
        name: "example/mod".to_string(),
        description: None,
        url: "https://github.com/example/mod".to_string(),
        version: None,
        author: None,
        stars: 0,
        downloads: 0,
        updated_at: None,
        license: None,
    };
    let encoded = serde_json::to_string(&entry).expect("serialize entry");
    let path = super::catalog::catalog_path(&root);
    fs::create_dir_all(path.parent().expect("catalog parent")).expect("create fixture");
    fs::write(
        &path,
        format!("{{\"version\":1,\"updated_unix\":0,\"entries\":[{encoded},{encoded}]}}"),
    )
    .expect("write duplicate catalog");
    let error = read_storefront_catalog(&root).expect_err("duplicate entries are refused");
    assert!(error.to_string().contains("more than once"), "{error}");
    fs::remove_dir_all(&root).expect("remove fixture");
}
