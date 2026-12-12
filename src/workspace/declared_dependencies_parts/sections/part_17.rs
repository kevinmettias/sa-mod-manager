
    #[test]
    fn a_disabled_provider_with_the_wrong_version_is_not_enabled()
    {
        let root = fixture_root();
        let fixture = DeclaredFixture {
            metadata_id: "app",
            format: "fabric",
            depends: &[],
            versioned_depends: &[("librarymod", ">=2.0")],
            breaks: &[],
        };
        write_mod_fixture(&root, "app", &fixture);
        write_mod(&root, "library", "librarymod", ModLinks { depends: &[], breaks: &[] });
        write_profile_row(&root, "app", ProfileRowState::Enabled);
        write_profile_row(&root, "library", ProfileRowState::Disabled);
        let requirements = collect_declared_requirements(&root, "test").fixture("collect");
        let mismatched = requirements
            .iter()
            .find(|requirement| requirement.dependency == "librarymod")
            .fixture("requirement");
        assert_eq!(mismatched.status, DECLARED_STATUS_VERSION_MISMATCH);
        assert!(!mismatched.provider_enabled);

        let report = satisfy_declared_dependencies(&root, "test").fixture("satisfy");
        assert!(report.enabled.is_empty(), "enabling would not satisfy it");
        assert_eq!(report.refused.len(), 1);
        assert_eq!(report.refused[0].dependency, "librarymod");
        let profile = load_profile_for_edit(&root, "test").fixture("read profile");
        assert!(profile
            .mods
            .iter()
            .any(|entry| entry.id == "library" && !entry.enabled));
        crate::test_support::remove_fixture_tree(&root);
    }
