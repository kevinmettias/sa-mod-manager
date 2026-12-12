
    #[test]
    fn provider_selection_is_deterministic_when_two_mods_declare_it()
    {
        let root = fixture_root();
        write_mod(&root, "app", "app", ModLinks { depends: &["librarymod"], breaks: &[] });
        // Create the higher id first: directory order would pick zeta, the
        // sorted rule must pick alpha both for the report and for --satisfy.
        write_mod(&root, "zeta", "librarymod", ModLinks { depends: &[], breaks: &[] });
        write_mod(&root, "alpha", "librarymod", ModLinks { depends: &[], breaks: &[] });
        write_profile_row(&root, "app", ProfileRowState::Enabled);
        write_profile_row(&root, "zeta", ProfileRowState::Disabled);
        write_profile_row(&root, "alpha", ProfileRowState::Disabled);
        let requirements = collect_declared_requirements(&root, "test").fixture("collect");
        let requirement = requirements
            .iter()
            .find(|requirement| requirement.dependency == "librarymod")
            .fixture("requirement");
        assert_eq!(requirement.provider.as_deref(), Some("alpha"));
        assert_eq!(requirement.status, DECLARED_STATUS_AVAILABLE);

        let report = satisfy_declared_dependencies(&root, "test").fixture("satisfy");
        assert_eq!(report.enabled.len(), 1);
        assert_eq!(report.enabled[0].provider, "alpha");
        let profile = load_profile_for_edit(&root, "test").fixture("read profile");
        assert!(profile
            .mods
            .iter()
            .any(|entry| entry.id == "alpha" && entry.enabled));
        assert!(profile
            .mods
            .iter()
            .any(|entry| entry.id == "zeta" && !entry.enabled));
        crate::test_support::remove_fixture_tree(&root);
    }
