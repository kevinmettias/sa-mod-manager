
    #[test]
    fn declared_requirements_are_classified()
    {
        let root = fixture_root();
        // The app names its dependency by ecosystem id, not by library id.
        write_mod(&root, "app", "app", ModLinks { depends: &["librarymod", "fabricloader", "absentmod"], breaks: &["rivalmod"] });
        write_mod(&root, "library", "librarymod", ModLinks { depends: &[], breaks: &[] });
        write_mod(&root, "rival", "rivalmod", ModLinks { depends: &[], breaks: &[] });
        write_profile_row(&root, "app", ProfileRowState::Enabled);
        write_profile_row(&root, "library", ProfileRowState::Disabled);
        write_profile_row(&root, "rival", ProfileRowState::Enabled);
        let requirements = collect_declared_requirements(&root, "test").fixture("collect");
        assert_eq!(
            status_of(&requirements, "librarymod"),
            DECLARED_STATUS_AVAILABLE
        );
        let library = requirements
            .iter()
            .find(|requirement| requirement.dependency == "librarymod")
            .fixture("library requirement");
        assert_eq!(library.provider.as_deref(), Some("library"));
        assert!(!library.provider_enabled);
        assert_eq!(
            status_of(&requirements, "fabricloader"),
            DECLARED_STATUS_PLATFORM
        );
        assert_eq!(status_of(&requirements, "absentmod"), DECLARED_STATUS_MISSING);
        assert_eq!(
            status_of(&requirements, "rivalmod"),
            DECLARED_STATUS_CONFLICTING
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
