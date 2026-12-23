use super::*;

/// Fixture values: the provider response under judgment is what these name.
const SAMPLE_ASSET_SMALL_BYTES: u64 = 10;
const SAMPLE_ASSET_LARGE_BYTES: u64 = 20;
const SAMPLE_ASSET_COUNT: usize = 2;
const SAMPLE_MOD_ID: u64 = 233008;
const SAMPLE_FILE_COUNT: usize = 3;
const SAMPLE_OPTIONAL_SIZE_KB: u64 = 10;
const SAMPLE_MAIN_SIZE_KB: u64 = 20;
const SAMPLE_NEWER_SIZE_KB: u64 = 30;
const SAMPLE_SECOND_FILE_ID: u64 = 2;
const SAMPLE_THIRD_FILE_ID: u64 = 3;
const SAMPLE_RETRY_AFTER_SECS: u64 = 5;
const SAMPLE_RESET_ONLY_SECS: u64 = 7;
const SAMPLE_BACKOFF_ATTEMPT_THREE: u32 = 3;
const SAMPLE_BACKOFF_SECS_AT_ONE: u64 = 2;
const SAMPLE_BACKOFF_SECS_AT_THREE: u64 = 8;
const SAMPLE_NONSENSE_RESET_SECS: u64 = 3;
const SAMPLE_CHUNK_BYTES: u64 = 1024;
const SAMPLE_RELEASE_COUNT: usize = 2;

#[test]
fn an_asset_pattern_that_matches_nothing_selects_no_asset()
{
    // A source's asset pattern picks one of a release's archives. When a
    // later release renamed that archive, the pattern matched nothing and
    // the first archive was taken instead: its own hash checked out, so
    // another build (the VC one for an SA source) was imported as the mod.
    let asset = |name: &str| GitHubAsset {
        name: name.to_string(),
        url: format!("https://example.invalid/{name}"),
        size: Some(1),
        sha256: Some("abc".to_string()),
    };
    let release = GitHubRelease {
        tag: "v2.0".to_string(),
        name: None,
        page_url: None,
        prerelease: false,
        assets: vec![asset("Mod-VC.zip"), asset("Mod_SA.zip")],
    };

    assert!(
        select_github_asset(&release, Some("mod-sa"))
            .expect("no match is not an error")
            .is_none()
    );
    assert_eq!(
        select_github_asset(&release, Some("mod_sa"))
            .expect("one match")
            .map(|asset| asset.name.as_str()),
        Some("Mod_SA.zip")
    );
    assert!(
        select_github_asset(&release, Some("mod"))
            .expect_err("two matching assets are ambiguous")
            .contains("Mod-VC.zip")
    );
}

#[test]
fn parses_release_and_prefers_an_archive()
{
    let release = parse_github_release(&release()).fixture("parse");
    assert_eq!(release.tag, "v1.2.3"); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
    assert_eq!(release.page_url.as_deref(), Some("https://github.com/owner/repo/releases/tag/v1.2.3")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
    assert_eq!(release.assets.len(), SAMPLE_ASSET_COUNT);
    assert_eq!(release.assets.get(1).fixture("the second asset").sha256.as_deref(), Some("abc123"));
    let asset = select_github_asset(&release, None)
        .expect("one archive asset")
        .expect("asset selected");
    assert_eq!(asset.name, "mod-1.2.3.zip"); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
    let selected = select_github_asset(&release, Some("source"))
        .expect("one matching asset")
        .expect("pattern selected");
    assert_eq!(selected.name, "source.tar.gz");
}

fn release() -> serde_json::Value
{
    return serde_json::json!({
        "tag_name": "v1.2.3",
        "name": "Version 1.2.3",
        "html_url": "https://github.com/owner/repo/releases/tag/v1.2.3",
        "assets": [
            { "name": "source.tar.gz", "browser_download_url": "https://example.invalid/source.tar.gz", "size": SAMPLE_ASSET_SMALL_BYTES },
            { "name": "mod-1.2.3.zip", "browser_download_url": "https://example.invalid/mod.zip", "size": SAMPLE_ASSET_LARGE_BYTES, "digest": "sha256:abc123" }
        ]
    });
}

#[test]
fn parses_nexus_presentation_metadata_and_tolerates_missing_fields()
{
    let metadata = parse_nexus_mod_metadata(&serde_json::json!({
        "mod_id": SAMPLE_MOD_ID,
        "name": "Prop Vehicles Project",
        "author": "Makar_SmW86",
        "version": "1.4",
        "summary": "Adds abandoned vehicles.",
        "description": "[b]Abandoned cars[/b] around San Andreas.",
        "picture_url": "https://staticdelivery.nexusmods.com/mods/233008.png"
    }));
    assert_eq!(metadata.name.as_deref(), Some("Prop Vehicles Project"));
    assert_eq!(metadata.author.as_deref(), Some("Makar_SmW86"));
    assert_eq!(metadata.version.as_deref(), Some("1.4")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
    assert_eq!(metadata.picture_url.as_deref(), Some("https://staticdelivery.nexusmods.com/mods/233008.png"));

    // A moderated page can omit name/summary/description/picture.
    let sparse = parse_nexus_mod_metadata(&serde_json::json!({ "mod_id": 1, "version": "1" }));
    assert_eq!(sparse.name, None);
    assert_eq!(sparse.summary, None);
    assert_eq!(sparse.picture_url, None);
}

#[test]
fn parses_nexus_files_and_picks_the_main_file()
{
    let files = parse_nexus_files(&serde_json::json!({
        "files": [
            { "file_id": 1, "file_name": "old.zip", "category_name": "OPTIONAL", "size_kb": SAMPLE_OPTIONAL_SIZE_KB },
            { "file_id": SAMPLE_SECOND_FILE_ID, "file_name": "main.zip", "category_name": "MAIN", "size_kb": SAMPLE_MAIN_SIZE_KB, "is_primary": true },
            { "file_id": SAMPLE_THIRD_FILE_ID, "file_name": "newer-main.zip", "category_name": "MAIN", "size_kb": SAMPLE_NEWER_SIZE_KB, "uploaded_time": "2026-01-01T00:00:00Z" }
        ]
    }));
    assert_eq!(files.len(), SAMPLE_FILE_COUNT);
    let main = select_nexus_main_file(&files)
        .expect("unique primary main file")
        .expect("main file selected");
    assert_eq!(main.name, "main.zip");
    assert_eq!(main.size, Some(SAMPLE_MAIN_SIZE_KB * BYTES_PER_KIB));
    let two_primaries = parse_nexus_files(&serde_json::json!({
        "files": [
            { "file_id": 1, "file_name": "one.zip", "category_name": "MAIN", "size_kb": SAMPLE_MAIN_SIZE_KB, "is_primary": true },
            { "file_id": 2, "file_name": "two.zip", "category_name": "MAIN", "size_kb": SAMPLE_MAIN_SIZE_KB, "is_primary": true }
        ]
    }));
    assert!(select_nexus_main_file(&two_primaries).is_err());
}


#[test]
fn provider_descriptors_cover_every_kind()
{
    for kind in provider_descriptors_cover_every_kind_cases()
    {
        assert!(provider_descriptor(kind).is_some(), "{kind}");
    }
    assert!(provider_descriptor(" NEXUS ").is_some());
    assert!(provider_descriptor("nope").is_none());
    assert!(provider_descriptor("nexus")
        .fixture("nexus")
        .requires_credential);
    assert!(provider_descriptor("page").fixture("page").conditional_get);
}


/// Cases for `provider_descriptors_cover_every_kind`, declared apart from the logic that reads them.
fn provider_descriptors_cover_every_kind_cases() -> Vec<&'static str>
{
    return vec!["manual", "github", "nexus", "page"];
}
#[test]
fn throttle_backoff_prefers_headers_and_caps()
{
    assert_eq!(throttle_backoff_seconds(Some("5"), Some("9"), 0), SAMPLE_RETRY_AFTER_SECS);
    assert_eq!(throttle_backoff_seconds(None, Some("7"), 0), SAMPLE_RESET_ONLY_SECS);
    assert_eq!(throttle_backoff_seconds(None, None, 0), 1);
    assert_eq!(throttle_backoff_seconds(None, None, 1), SAMPLE_BACKOFF_SECS_AT_ONE);
    assert_eq!(throttle_backoff_seconds(None, None, SAMPLE_BACKOFF_ATTEMPT_THREE), SAMPLE_BACKOFF_SECS_AT_THREE);
    assert_eq!(
        throttle_backoff_seconds(Some("3600"), None, 0),
        NEXUS_MAX_BACKOFF_SECS
    );
    assert_eq!(throttle_backoff_seconds(Some("nonsense"), Some("3"), 0), SAMPLE_NONSENSE_RESET_SECS);
}

#[test]
fn parses_nexus_version_and_download_link()
{
    let (version, name) = parse_nexus_mod(&serde_json::json!({
        "version": "2.1",
        "name": "A Mod"
    }))
    .fixture("mod");
    assert_eq!(version, "2.1"); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
    assert_eq!(name.as_deref(), Some("A Mod"));
    let link = parse_nexus_download_link(&serde_json::json!([
        { "name": "main.zip", "URI": "https://cdn.example/main.zip" }
    ]));
    assert_eq!(link.as_deref(), Some("https://cdn.example/main.zip"));
    assert!(parse_nexus_download_link(&serde_json::json!([
        { "name": "main.zip", "URI": "http://cdn.example/main.zip" }
    ]))
    .is_none());
}

#[test]
fn download_rejects_a_non_https_url()
{
    let destination = std::env::temp_dir().join("sa-mod-manager-http-reject.zip");
    let error = download_asset(
        "http://example.invalid/update.zip",
        &destination,
        None,
        SAMPLE_CHUNK_BYTES,
    )
    .expect_err("http must be rejected");
    assert!(format!("{error}").contains("HTTPS"));
    assert!(!destination.exists());
}

#[test]
fn a_release_without_a_tag_is_rejected()
{
    let value = serde_json::json!({ "assets": [] });
    assert!(matches!(
        parse_github_release(&value),
        Err(AppError::Usage(ref message)) if message.contains("tag_name")
    ));
}

#[test]
fn selects_a_release_by_tag_pattern()
{
    let releases = parse_github_releases(&serde_json::json!([
        { "tag_name": "desktop-v2.0.0", "assets": [] },
        { "tag_name": "android-v1.0.0", "assets": [] },
        { "assets": [] }
    ]));
    assert_eq!(releases.len(), SAMPLE_RELEASE_COUNT);
    assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        select_github_release(&releases, Some("android"), PrereleaseAllowance::StableOnly)
            .map(|release| release.tag.as_str()),
        Some("android-v1.0.0")
    );
    assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        select_github_release(&releases, None, PrereleaseAllowance::StableOnly)
            .map(|release| release.tag.as_str()),
        Some("desktop-v2.0.0")
    );
    assert!(select_github_release(&releases, Some("ios"), PrereleaseAllowance::StableOnly).is_none());
    let pre = parse_github_releases(&serde_json::json!([
        { "tag_name": "v2.0.0-rc1", "prerelease": true, "assets": [] },
        { "tag_name": "v1.9.0", "assets": [] }
    ]));
    assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        select_github_release(&pre, None, PrereleaseAllowance::StableOnly).map(|release| release.tag.as_str()),
        Some("v1.9.0")
    );
    assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        select_github_release(&pre, None, PrereleaseAllowance::Allow).map(|release| release.tag.as_str()),
        Some("v2.0.0-rc1")
    );
}

#[test]
fn extracts_a_version_after_a_page_marker()
{
    let html = "<h2>Version: 2.1.4</h2><p>needs GTA 1.0</p>";
    let (version, evidence) =
        extract_page_version(html, Some("Version:")).fixture("version");
    assert_eq!(version, "2.1.4"); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
    assert!(evidence.contains("2.1.4"));
    assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        extract_page_version(html, None).map(|(version, _)| version),
        Some("2.1.4".to_string())
    );
    assert!(extract_page_version(html, Some("Release:")).is_none());
}

#[test]
fn ignores_svg_version_attributes()
{
    let html =
        r#"<svg viewBox="0 0 16 16" version="1.1"><path/></svg><p>Version 4.2.0</p>"#;
    assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        extract_page_version(html, None).map(|(version, _)| version),
        Some("4.2.0".to_string())
    );
}

#[test]
fn reads_a_jsonish_version_without_a_marker()
{
    let html = r#"<script>{"version":"3.0.1"}</script>"#;
    assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        extract_page_version(html, None).map(|(version, _)| version),
        Some("3.0.1".to_string())
    );
    assert!(extract_page_version("<p>nothing here</p>", None).is_none());
}

#[test]
fn page_cache_roundtrips()
{
    // scope: allow: the counter only makes generated names unique within this process and carries no other state
    static NEXT_FIXTURE: std::sync::atomic::AtomicU64 =
        std::sync::atomic::AtomicU64::new(0);
    let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-page-cache-{}-{}-{}",
        std::process::id(),
        unix_now(),
        unique
    ));
    let url = "https://example.invalid/mod";
    let entry = PageVersion {
        version: "1.2.3".to_string(),
        evidence: "Version: 1.2.3".to_string(),
        etag: Some("abc".to_string()),
        last_modified: None,
    };
    write_page_cache(&root, url, Some("Version:"), &entry).fixture("write cache");
    assert!(
        read_page_cache(&root, url, Some("Other:")).is_none(),
        "a different pattern must not reuse the entry"
    );
    let loaded = read_page_cache(&root, url, Some("Version:")).fixture("read cache");
    assert_eq!(loaded.version, "1.2.3"); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
    assert_eq!(loaded.etag.as_deref(), Some("abc"));
    std::fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn nexus_file_selection_refuses_duplicate_file_ids()
{
    let files = parse_nexus_files(&serde_json::json!({
        "files": [
            { "file_id": 1, "file_name": "one.zip", "category_name": "MAIN", "size_kb": SAMPLE_MAIN_SIZE_KB, "is_primary": true },
            { "file_id": 1, "file_name": "two.zip", "category_name": "MAIN", "size_kb": SAMPLE_MAIN_SIZE_KB }
        ]
    }));
    let error = select_nexus_main_file(&files).expect_err("duplicate file ids are refused");
    assert!(error.contains("more than once"), "{error}");
    assert!(error.contains("file id 1"), "{error}");
}
