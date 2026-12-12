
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

    #[test]
    fn a_platform_dependency_is_never_matched_to_a_mod_named_after_it()
    {
        // A dependency on the loader itself (`forge`) was first matched to
        // library mods by substring, so an enabled `jei_forge` "provided"
        // Forge and its own version was checked against Forge's range: a
        // version-mismatch blocker Forge would never raise.
        let root = fixture_root();
        let app = DeclaredFixture {
            metadata_id: "app",
            format: "forge",
            depends: &[],
            versioned_depends: &[("forge", "[47,)")],
            breaks: &[],
        };
        write_mod_fixture(&root, "app", &app);
        let jei = DeclaredFixture {
            metadata_id: "jei",
            format: "forge",
            depends: &[],
            versioned_depends: &[],
            breaks: &[],
        };
        write_mod_fixture(&root, "jei_forge", &jei);
        write_profile_row(&root, "app", ProfileRowState::Enabled);
        write_profile_row(&root, "jei_forge", ProfileRowState::Enabled);

        let requirements = collect_declared_requirements(&root, "test").fixture("collect");

        assert_eq!(status_of(&requirements, "forge"), DECLARED_STATUS_PLATFORM);
        crate::test_support::remove_fixture_tree(&root);
    }
