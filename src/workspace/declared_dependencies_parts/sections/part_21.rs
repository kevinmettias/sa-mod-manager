
    #[test]
    fn satisfy_enables_the_imported_provider_once()
    {
        let root = fixture_root();
        write_mod(&root, "app", "app", ModLinks { depends: &["librarymod"], breaks: &[] });
        write_mod(&root, "library", "librarymod", ModLinks { depends: &[], breaks: &[] });
        write_profile_row(&root, "app", ProfileRowState::Enabled);
        write_profile_row(&root, "library", ProfileRowState::Disabled);
        let report = satisfy_declared_dependencies(&root, "test").fixture("satisfy");
        assert_eq!(report.enabled.len(), 1);
        assert_eq!(report.enabled[0].provider, "library");
        assert_eq!(report.enabled[0].dependent, "app");
        assert!(report.missing.is_empty());
        let requirements = collect_declared_requirements(&root, "test").fixture("recollect");
        assert_eq!(
            status_of(&requirements, "librarymod"),
            DECLARED_STATUS_SATISFIED
        );
        // A second pass has nothing left to enable.
        let again = satisfy_declared_dependencies(&root, "test").fixture("satisfy again");
        assert!(again.enabled.is_empty());
        let profile = load_profile_for_edit(&root, "test").fixture("read profile");
        assert_eq!(
            profile
                .mods
                .iter()
                .filter(|entry| entry.id == "library")
                .count(),
            1
        );
        assert!(profile
            .mods
            .iter()
            .any(|entry| entry.id == "library" && entry.enabled));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_mod_the_run_skips_declares_nothing_the_run_needs()
    {
        // A mod disabled in its own mod.json is skipped by every run, and
        // preflight reasons about what the run deploys. Its declared
        // dependencies were still checked, so a mod that never deploys
        // blocked the run with a missing or conflicting dependency.
        let root = fixture_root();
        write_mod(&root, "app", "app", ModLinks { depends: &["librarymod"], breaks: &["rivalmod"] });
        write_mod(&root, "rival", "rivalmod", ModLinks { depends: &[], breaks: &[] });
        let config = state_directory(&root).join("mods").join("app").join("mod.json");
        let mut app: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&config).fixture("read app")).fixture("parse app");
        app["enabled"] = serde_json::json!(false);
        fs::write(&config, app.to_string()).fixture("turn app off in its mod.json");
        write_profile_row(&root, "app", ProfileRowState::Enabled);
        write_profile_row(&root, "rival", ProfileRowState::Enabled);

        let requirements = collect_declared_requirements(&root, "test").fixture("collect");

        assert!(
            requirements.iter().all(|requirement| requirement.dependent != "app"),
            "{requirements:?}"
        );
        crate::test_support::remove_fixture_tree(&root);
    }
