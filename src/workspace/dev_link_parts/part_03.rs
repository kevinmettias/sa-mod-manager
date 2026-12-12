
#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
    use super::*;

    /// Fixture values: the linked folder under judgment is what these name.
    const SAMPLE_LOAD_ORDER: i32 = 10;
    const SAMPLE_BYTES: u64 = 3;
    const SAMPLE_FILE_COUNT: usize = 2;
    const SAMPLE_TOTAL_BYTES: u64 = 6;
    use std::env;
    use std::path::PathBuf;

    /// Fixture paths handed back by `unlink_fixture`.
    struct UnlinkFixture
    {
        root: PathBuf,
        source: PathBuf,
    }

    #[test]
    fn unlink_removes_the_package_config_and_every_profile_membership()
    {
        let UnlinkFixture { root, source } = unlink_fixture("full");
        let state = state_directory(&root);
        let report = unlink_dev_package(&root, "dev1", None).fixture("unlink");
        assert!(report.package_removed);
        assert_eq!(report.profiles, vec!["p1".to_string(), "p2".to_string()]);
        assert!(!state.join("local-packages").join("dev1").exists());
        assert!(!state.join("mods").join("dev1").exists());
        assert!(source.is_dir(), "the developer's folder is never touched");
        assert!(
            load_profile_for_edit(&root, "p1")
                .fixture("read profile")
                .mods
                .is_empty()
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn unlinking_a_package_forgets_it_like_removing_a_mod()
    {
        // `mod remove` keeps the profiles it rewrites recoverable and forgets
        // the mod's title and notes, which are keyed by its id. Unlinking a
        // dev folder rewrote the same profiles with no copy kept, and left
        // the title and notes for the next package linked or imported under
        // that id.
        let UnlinkFixture { root, source } = unlink_fixture("records");
        let state = state_directory(&root);
        let mut records = BTreeMap::new();
        records.insert(
            "dev1".to_string(),
            crate::prelude::ModDisplayRecord {
                title: Some("Dev build".to_string()),
                source_kind: "local".to_string(),
                ..Default::default()
            },
        );
        crate::workspace::write_display_meta(&state, &records).fixture("write display records");
        let mut meta = BTreeMap::new();
        meta.insert(
            "dev1".to_string(),
            crate::workspace::ModMeta {
                note: "notes on the dev build".to_string(),
                ..Default::default()
            },
        );
        crate::workspace::write_mod_meta(&state, &meta).fixture("write mod notes");

        unlink_dev_package(&root, "dev1", None).fixture("unlink");

        assert!(!crate::workspace::read_display_meta(&state).contains_key("dev1"), "its title is gone");
        assert!(!crate::workspace::read_mod_meta(&state).contains_key("dev1"), "its notes are gone");
        let kept_profiles = crate::workspace::trash::list_trash(&root)
            .fixture("list trash")
            .iter()
            .flat_map(|batch| batch.entries.iter())
            .filter(|entry| entry.original.ends_with("p1.json"))
            .count();
        assert_eq!(kept_profiles, 1, "the rewritten profile stays recoverable");
        assert!(source.is_dir(), "the developer's folder is never touched");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn unlinking_waits_for_a_live_run()
    {
        // Unlinking a package everywhere removes it like `mod remove`: its
        // config goes to the trash and every profile drops it. The command
        // line held the run lock for that, the UI did not, so unlinking from
        // the UI during a run pulled a mod's config out from under the copy.
        let UnlinkFixture { root, source: _ } = unlink_fixture("locked");
        let live_run = crate::planning::acquire_run_lock(&root).fixture("a run is live");
        // What the UI calls; it takes no lock of its own.
        let unlinked = unlink_dev_package(&root, "dev1", None);
        assert!(unlinked.is_err(), "unlinking waits for the run");
        assert!(state_directory(&root).join("mods").join("dev1").exists(), "the config stays");
        drop(live_run);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn unlink_refuses_an_imported_mod_that_is_not_a_local_package()
    {
        // Nothing checked the id named a linked local package, so
        // `dev-unlink plain` dropped an ordinary imported mod from every
        // profile and trashed its config, orphaning its library copy.
        let UnlinkFixture { root, source: _source } = unlink_fixture("imported");
        let state = state_directory(&root);
        fs::create_dir_all(state.join("mods").join("plain")).fixture("config dir");
        fs::write(
            state.join("mods").join("plain").join("mod.json"),
            r#"{"version":1,"id":"plain","package":"plain.zip","enabled":true,"install_roots":[]}"#,
        )
        .fixture("write config");
        let mut profile = load_profile_for_edit(&root, "p1").fixture("read p1");
        profile.mods.push(crate::prelude::ProfileModEntry {
            id: "plain".to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: state.join("mods").join("plain").join("mod.json"),
            ..Default::default()
        });
        write_profile_json(&root, &profile).fixture("write p1");

        let refused = unlink_dev_package(&root, "plain", None);

        assert!(refused.is_err(), "an imported mod is not unlinked");
        assert!(state.join("mods").join("plain").join("mod.json").is_file());
        assert!(
            load_profile_for_edit(&root, "p1")
                .fixture("read p1")
                .mods
                .iter()
                .any(|entry| entry.id == "plain"),
            "its profile membership stays"
        );
        assert!(unlink_dev_package(&root, "plain", Some("p1")).is_err());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn profile_scoped_unlink_keeps_the_package_for_other_profiles()
    {
        let UnlinkFixture { root, source: _source } = unlink_fixture("scoped");
        let state = state_directory(&root);
        let report = unlink_dev_package(&root, "dev1", Some("p1")).fixture("unlink");
        assert!(!report.package_removed);
        assert_eq!(report.profiles, vec!["p1".to_string()]);
        assert!(state.join("local-packages").join("dev1").is_dir());
        assert!(state.join("mods").join("dev1").is_dir());
        assert!(
            load_profile_for_edit(&root, "p1")
                .fixture("read p1")
                .mods
                .is_empty()
        );
        assert_eq!(
            load_profile_for_edit(&root, "p2")
                .fixture("read p2")
                .mods
                .len(),
            1,
            "the other profile keeps its membership"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn local_package_status_reports_drift_profile_state_and_missing_sources()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-dev-status-{}-{}",
            std::process::id(),
            unix_now()
        ));
        if root.exists()
        {
            fs::remove_dir_all(&root).fixture("clear fixture");
        }
        let state = state_directory(&root);
        let source = root.join("MyDevMod");
        fs::create_dir_all(&source).fixture("create source");
        fs::write(source.join("a.cfg"), b"abc").fixture("write source");
        fs::write(source.join("b.cfg"), b"def").fixture("write source");
        let packages = state.join("local-packages");
        fs::create_dir_all(packages.join("mymod")).fixture("create manifest dir");
        fs::write(
            packages.join("mymod").join("manifest.json"),
            serde_json::json!({
                "version": 1,
                "id": "mymod",
                "name": "MyDevMod",
                "source": source.display().to_string(),
                "target": "modloader/MyDevMod",
                "kind": "dev",
                "files": 1,
                "bytes": SAMPLE_BYTES,
                "created_unix": 1,
            })
            .to_string(),
        )
        .fixture("write manifest");
        fs::create_dir_all(packages.join("gone")).fixture("create manifest dir");
        fs::write(
            packages.join("gone").join("manifest.json"),
            serde_json::json!({
                "version": 1,
                "id": "gone",
                "name": "gone",
                "source": root.join("absent").display().to_string(),
            })
            .to_string(),
        )
        .fixture("write manifest");
        let gone_config = state.join("mods").join("gone");
        fs::create_dir_all(&gone_config).fixture("create config dir");
        fs::write(
            gone_config.join("mod.json"),
            serde_json::json!({
                "version": 1,
                "id": "gone",
                "package": "x",
                "enabled": false,
                "install_roots": [{
                    "source": ".",
                    "target": "modloader/Gone",
                    "kind": "modloader",
                    "enabled": true,
                    "optional": false,
                }],
            })
            .to_string(),
        )
        .fixture("write config");
        let profiles = state.join("profiles");
        fs::create_dir_all(&profiles).fixture("create profiles");
        fs::write(
            profiles.join("p.json"),
            serde_json::json!({
                "version": 1,
                "name": "p",
                "mods": [{"id": "mymod", "enabled": true, "load_order": 0, "config": "x.json"}],
            })
            .to_string(),
        )
        .fixture("write profile");

        let statuses = collect_local_packages(&root, "p").fixture("collect local packages");
        assert_eq!(statuses.len(), SAMPLE_FILE_COUNT);
        let linked = statuses.iter().find(|status| status.id == "mymod").fixture("linked");
        assert_eq!(linked.kind, "dev");
        assert_eq!(linked.target.as_deref(), Some("modloader/MyDevMod"));
        assert!(linked.source_exists);
        assert_eq!(linked.recorded_files, 1);
        assert_eq!(linked.current_files, SAMPLE_FILE_COUNT);
        assert_eq!(linked.current_bytes, SAMPLE_TOTAL_BYTES);
        assert!(linked.in_profile);
        assert!(linked.enabled);

        let missing = statuses.iter().find(|status| status.id == "gone").fixture("gone");
        assert_eq!(missing.kind, "adopt");
        assert_eq!(missing.target.as_deref(), Some("modloader/Gone"));
        assert!(!missing.source_exists);
        assert_eq!(missing.current_files, 0);
        assert!(!missing.in_profile);
        assert!(!missing.enabled);
        assert!(
            linked.drift.is_none(),
            "a manifest without fingerprints cannot claim a file-level diff"
        );
        refresh_local_package(&root, "mymod").fixture("refresh baseline");
        let refreshed = collect_local_packages(&root, "p").fixture("collect after refresh");
        let linked = refreshed
            .iter()
            .find(|status| status.id == "mymod")
            .fixture("linked");
        assert_eq!(linked.recorded_files, SAMPLE_FILE_COUNT, "refresh records the current counts");
        assert!(
            linked
                .drift
                .as_ref()
                .is_some_and(|drift| drift.changed.is_empty()
                    && drift.added.is_empty()
                    && drift.removed.is_empty()),
            "refresh makes the current files the baseline"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_relative_dev_source_is_recorded_as_an_absolute_path()
    {
        // The source was recorded as typed. A relative path then resolved
        // against the current folder of whatever process deployed it later
        // (the UI, the Steam shim, another shell), so the dev mod silently
        // went missing from runs.
        let stamp = format!("{}-{}", std::process::id(), unix_now());
        let top = PathBuf::from("target").join(format!("dev-link-relative-{stamp}"));
        let relative = top.join("MyMod");
        fs::create_dir_all(relative.join("scripts")).fixture("create source");
        fs::write(relative.join("scripts").join("a.cs"), b"abc").fixture("write source");
        let root = env::temp_dir().join(format!("sa-mod-manager-dev-relative-{stamp}"));

        let report = link_dev_folder(DevLinkRequest {
            game_root: &root,
            profile: "dev",
            source: &relative,
            target: "CLEO",
            id: None,
            source_subpath: None,
        })
        .fixture("link dev folder");

        assert!(Path::new(&report.source).is_absolute(), "{}", report.source);
        let config = crate::prelude::read_mod_config_json(
            &state_directory(&root).join("mods").join(&report.id).join("mod.json"),
        )
        .fixture("read config");
        assert!(
            config.source_root.as_ref().is_some_and(|source| source.is_absolute()),
            "{:?}",
            config.source_root
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
        fs::remove_dir_all(&top).fixture("remove source fixture");
    }

    #[test]
    fn dev_link_fingerprints_report_file_drift()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-dev-drift-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = root.join("MyDevMod");
        fs::create_dir_all(source.join("scripts")).fixture("create source");
        fs::write(source.join("scripts").join("a.cs"), b"abc").fixture("write source");
        fs::write(source.join("scripts").join("b.cs"), b"def").fixture("write source");

        let report = link_dev_folder(DevLinkRequest {
            game_root: &root,
            profile: "dev",
            source: &source,
            target: "CLEO",
            id: Some("mymod"),
            source_subpath: None,
        })
        .fixture("link dev folder");
        assert_eq!(report.files, SAMPLE_FILE_COUNT);

        let statuses = collect_local_packages(&root, "dev").fixture("collect");
        let status = statuses
            .iter()
            .find(|status| status.id == "mymod")
            .fixture("linked package");
        let drift = status.drift.as_ref().fixture("fingerprints are recorded");
        assert!(
            drift.changed.is_empty() && drift.added.is_empty() && drift.removed.is_empty(),
            "a just-linked folder has no drift"
        );

        fs::write(source.join("scripts").join("a.cs"), b"abcd").fixture("edit source");
        fs::write(source.join("scripts").join("c.cs"), b"new").fixture("add source");
        fs::remove_file(source.join("scripts").join("b.cs")).fixture("remove source");
        let statuses = collect_local_packages(&root, "dev").fixture("collect again");
        let drift = statuses
            .iter()
            .find(|status| status.id == "mymod")
            .fixture("linked package")
            .drift
            .as_ref()
            .fixture("fingerprints are recorded");
        assert_eq!(drift.changed, vec!["scripts/a.cs".to_string()]);
        assert_eq!(drift.added, vec!["scripts/c.cs".to_string()]);
        assert_eq!(drift.removed, vec!["scripts/b.cs".to_string()]);

        refresh_local_package(&root, "mymod").fixture("refresh baseline");
        let statuses = collect_local_packages(&root, "dev").fixture("collect after refresh");
        let status = statuses
            .iter()
            .find(|status| status.id == "mymod")
            .fixture("linked package");
        assert_eq!(status.recorded_files, status.current_files);
        let drift = status.drift.as_ref().fixture("fingerprints are recorded");
        assert!(
            drift.changed.is_empty() && drift.added.is_empty() && drift.removed.is_empty(),
            "a refreshed baseline reports no drift"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn unlink_fixture(name: &str) -> UnlinkFixture
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-dev-unlink-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        if root.exists()
        {
            fs::remove_dir_all(&root).fixture("clear fixture");
        }
        let state = state_directory(&root);
        let source = root.join("DevSource");
        fs::create_dir_all(&source).fixture("create source");
        fs::write(source.join("a.cfg"), b"dev").fixture("write source");
        fs::create_dir_all(state.join("local-packages").join("dev1")).fixture("package dir");
        fs::write(
            state.join("local-packages").join("dev1").join("manifest.json"),
            serde_json::json!({
                "version": 1,
                "id": "dev1",
                "name": "DevSource",
                "source": source.display().to_string(),
                "target": "modloader/DevSource",
            })
            .to_string(),
        )
        .fixture("write manifest");
        fs::create_dir_all(state.join("mods").join("dev1")).fixture("config dir");
        fs::write(
            state.join("mods").join("dev1").join("mod.json"),
            serde_json::json!({
                "version": 1,
                "id": "dev1",
                "package": "x",
                "enabled": true,
                "install_roots": [{
                    "source": ".",
                    "target": "modloader/DevSource",
                    "kind": "modloader",
                    "enabled": true,
                    "optional": false,
                }],
            })
            .to_string(),
        )
        .fixture("write config");
        for profile in ["p1", "p2"]
        {
            fs::create_dir_all(state.join("profiles")).fixture("profiles");
            fs::write(
                state.join("profiles").join(format!("{profile}.json")),
                serde_json::json!({
                    "version": 1,
                    "name": profile,
                    "mods": [{"id": "dev1", "enabled": true, "load_order": 0, "config": "dev1"}],
                })
                .to_string(),
            )
            .fixture("write profile");
        }
        return UnlinkFixture { root, source };
    }

    #[test]
    fn linking_a_dev_folder_waits_for_a_live_run()
    {
        // Like unlinking: the command line held the run lock, the UI did not.
        let stamp = format!("{}-{}", std::process::id(), unix_now());
        let root = env::temp_dir().join(format!("sa-mod-manager-dev-link-locked-{stamp}"));
        let source = root.join("MyMod");
        fs::create_dir_all(source.join("scripts")).fixture("create source");
        fs::write(source.join("scripts").join("a.cs"), b"abc").fixture("write source");
        let request = || DevLinkRequest {
            game_root: &root,
            profile: "dev",
            source: &source,
            target: "CLEO",
            id: None,
            source_subpath: None,
        };

        let live_run = crate::planning::acquire_run_lock(&root).fixture("a run is live");
        assert!(link_dev_folder(request()).is_err(), "linking waits for the run");
        drop(live_run);
        link_dev_folder(request()).fixture("link once the run ends");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
