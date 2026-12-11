
    #[test]
    fn satisfy_enables_the_imported_provider_once()
    {
        let root = fixture_root();
        write_mod(&root, "app", "app", ModLinks { depends: &["librarymod"], breaks: &[] });
        write_mod(&root, "library", "librarymod", ModLinks { depends: &[], breaks: &[] });
        write_profile_row(&root, "app", ProfileRowState::Enabled);
        write_profile_row(&root, "library", ProfileRowState::Disabled);
        let report = satisfy_declared_dependencies(&root, "test").expect("satisfy");
        assert_eq!(report.enabled.len(), 1);
        assert_eq!(report.enabled[0].provider, "library");
        assert_eq!(report.enabled[0].dependent, "app");
        assert!(report.missing.is_empty());
        let requirements = collect_declared_requirements(&root, "test").expect("recollect");
        assert_eq!(
            status_of(&requirements, "librarymod"),
            DECLARED_STATUS_SATISFIED
        );
        // A second pass has nothing left to enable.
        let again = satisfy_declared_dependencies(&root, "test").expect("satisfy again");
        assert!(again.enabled.is_empty());
        let profile = load_profile_for_edit(&root, "test").expect("read profile");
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
        fs::remove_dir_all(&root).expect("remove fixture");
    }
