
    #[test]
    fn platform_ids_are_scoped_to_the_declaring_ecosystem()
    {
        let root = fixture_root();
        // A Forge document requiring Fabric's loader names a real dependency;
        // only the ids its own ecosystem supplies are platform.
        let fixture = DeclaredFixture {
            metadata_id: "app",
            format: "forge",
            depends: &["forge", "minecraft", "fabricloader"],
            versioned_depends: &[],
            breaks: &[],
        };
        write_mod_fixture(&root, "app", &fixture);
        write_profile_row(&root, "app", ProfileRowState::Enabled);
        let requirements = collect_declared_requirements(&root, "test").fixture("collect");
        assert_eq!(status_of(&requirements, "forge"), DECLARED_STATUS_PLATFORM);
        assert_eq!(
            status_of(&requirements, "minecraft"),
            DECLARED_STATUS_PLATFORM
        );
        assert_eq!(
            status_of(&requirements, "fabricloader"),
            DECLARED_STATUS_MISSING,
            "another ecosystem's loader is not platform"
        );
        crate::test_support::remove_fixture_tree(&root);
    }
