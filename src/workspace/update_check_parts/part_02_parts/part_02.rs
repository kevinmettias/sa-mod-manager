#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_confirmed_manual_source_reports_an_update()
    {
        let root = test_fixture(
            r#"{"version":1,"id":"m","package":"x","enabled":true,"install_roots":[],"release_version":"1.2","update_source":{"kind":"manual","manual_latest_version":"1.3","confirmed":true}}"#,
        );
        let report = check_updates(&root).fixture("check");
        assert_eq!(report.items.len(), 1);
        assert_eq!(report.items[0].status, "update-available");
        assert_eq!(report.items[0].relation, "newer");
        assert_eq!(report.items[0].scheme, "numeric");
        assert!(state_directory(&root)
            .join("update")
            .join("cache")
            .join("m.json")
            .is_file());
        let cache = read_update_cache(&root);
        assert_eq!(
            cache.get("m").map(|item| item.status.as_str()),
            Some("update-available")
        );
        std::fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_cached_result_is_not_shown_once_the_mod_is_at_another_version()
    {
        // A cached result names the version it compared. Every writer that
        // changes a mod's version had to remember to drop it, and restoring
        // an earlier version, re-importing a newer one or restoring a profile
        // bundle did not: the badge and `update status` kept offering an
        // update from a version the mod no longer had, or called a rolled-back
        // mod up to date.
        let root = test_fixture(
            r#"{"version":1,"id":"m","package":"x","enabled":true,"install_roots":[],"release_version":"1.2","update_source":{"kind":"manual","manual_latest_version":"1.3","confirmed":true}}"#,
        );
        check_updates(&root).fixture("check");
        assert_eq!(
            read_update_cache(&root).get("m").map(|item| item.status.clone()).as_deref(),
            Some("update-available")
        );
        std::fs::write(
            state_directory(&root).join("mods").join("m").join("mod.json"),
            r#"{"version":1,"id":"m","package":"x","enabled":true,"install_roots":[],"release_version":"1.3","update_source":{"kind":"manual","manual_latest_version":"1.3","confirmed":true}}"#,
        )
        .fixture("the mod is now at 1.3");

        let cached = read_update_cache(&root);
        assert!(
            !cached.contains_key("m"),
            "no result for a version the mod no longer has: {:?}",
            cached.get("m").map(|item| (&item.current_version, &item.status))
        );
        std::fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn pinning_a_mod_clears_its_earlier_update_result()
    {
        // A pinned or ignored mod is skipped by every check, which left its
        // last result cached: the badge and panel kept saying an update was
        // available forever after the owner pinned it.
        let root = test_fixture(
            r#"{"version":1,"id":"m","package":"x","enabled":true,"install_roots":[],"release_version":"1.2","update_source":{"kind":"manual","manual_latest_version":"1.3","confirmed":true}}"#,
        );
        check_updates(&root).fixture("first check");
        assert!(read_update_cache(&root).contains_key("m"));
        std::fs::write(
            state_directory(&root).join("mods").join("m").join("mod.json"),
            r#"{"version":1,"id":"m","package":"x","enabled":true,"install_roots":[],"release_version":"1.2","update_source":{"kind":"manual","manual_latest_version":"1.3","confirmed":true},"update_policy":{"mode":"pinned"}}"#,
        )
        .fixture("pin the mod");

        check_updates(&root).fixture("check again");

        assert!(
            !read_update_cache(&root).contains_key("m"),
            "a pinned mod has no update result: {:?}",
            read_update_cache(&root).get("m").map(|item| &item.status)
        );
        std::fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn versionless_mods_are_needs_version_not_an_update()
    {
        let root = test_fixture(
            r#"{"version":1,"id":"m","package":"x","enabled":true,"install_roots":[],"update_source":{"kind":"manual","manual_latest_version":"1.3","confirmed":true}}"#,
        );
        let report = check_updates(&root).fixture("check");
        assert_eq!(report.items[0].status, "needs-version");
        assert_eq!(report.items[0].relation, "unknown");
        std::fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_mod_filter_checks_only_that_mod()
    {
        let root = test_fixture(
            r#"{"version":1,"id":"m","package":"x","enabled":true,"install_roots":[],"release_version":"1.2","update_source":{"kind":"manual","manual_latest_version":"1.3","confirmed":true}}"#,
        );
        let other = state_directory(&root).join("mods").join("n");
        std::fs::create_dir_all(&other).fixture("create other");
        std::fs::write(
            other.join("mod.json"),
            r#"{"version":1,"id":"n","package":"y","enabled":true,"install_roots":[],"release_version":"2.0","update_source":{"kind":"manual","manual_latest_version":"2.1","confirmed":true}}"#,
        )
        .fixture("write other");
        let report = check_updates_matching(&root, Some("n")).fixture("check");
        assert_eq!(report.items.len(), 1);
        assert_eq!(report.items[0].mod_id, "n");
        assert!(report.skipped.is_empty());
        assert!(check_updates_matching(&root, Some("missing")).is_err());

        // Profile scope keeps only the profile's members.
        let members: BTreeSet<String> = ["m".to_string()].into_iter().collect();
        let scoped = check_updates_internal(&root, None, Some(&members)).fixture("scoped");
        assert_eq!(scoped.items.len(), 1);
        assert_eq!(scoped.items[0].mod_id, "m");
        std::fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn unconfirmed_and_missing_sources_are_skipped()
    {
        let root = test_fixture(
            r#"{"version":1,"id":"m","package":"x","enabled":true,"install_roots":[],"update_source":{"kind":"manual","manual_latest_version":"1.3"}}"#,
        );
        let report = check_updates(&root).fixture("check");
        assert!(report.items.is_empty());
        assert_eq!(report.skipped.len(), 1);
        assert!(report.skipped[0].contains("not confirmed"));
        std::fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn the_index_is_the_fast_path_for_reading_the_cache()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-update-index-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let path = cache_index_path(&root);
        fs::create_dir_all(path.parent().fixture("index parent")).fixture("index dir");
        // The cached result describes the mod as installed, at 1.0.
        let config = state_directory(&root).join("mods").join("m").join("mod.json");
        fs::create_dir_all(config.parent().fixture("config dir")).fixture("create fixture");
        fs::write(&config, r#"{"version":1,"id":"m","package":"x","install_roots":[],"release_version":"1.0"}"#)
            .fixture("write config");
        let body = serde_json::json!({
            "version": 1,
            "generated_unix": 1,
            "items": {
                "m": {
                    "mod_id": "m",
                    "current_version": "1.0",
                    "latest_version": "2.0",
                    "scheme": "numeric",
                    "relation": "newer",
                    "status": "update-available",
                    "source_kind": "manual",
                    "page_url": null,
                    "download_url": null,
                    "download_name": null,
                    "download_sha256": null,
                    "download_size": null,
                    "evidence": null,
                    "confidence": null,
                    "checked_unix": SAMPLE_CHECKED_UNIX
                }
            }
        });
        fs::write(&path, serde_json::to_string(&body).fixture("index")).fixture("write index");
        let cache = read_update_cache(&root);
        assert_eq!(cache.len(), 1);
        assert_eq!(cache["m"].latest_version, "2.0"); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats

        // A malformed index falls back to the per-mod files (none here).
        fs::write(&path, "{not json").fixture("break index");
        assert!(read_update_cache(&root).is_empty());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn test_fixture(config: &str) -> PathBuf
    {
        // scope: allow: the counter only makes generated names unique within this process and carries no other state
        static NEXT_FIXTURE: std::sync::atomic::AtomicU64 =
            std::sync::atomic::AtomicU64::new(0);
        let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-update-check-{}-{}-{}",
            std::process::id(),
            unix_now(),
            unique
        ));
        let dir = state_directory(&root).join("mods").join("m");
        std::fs::create_dir_all(&dir).fixture("create fixture");
        std::fs::write(dir.join("mod.json"), config).fixture("write config");
        return root;
    }
}
