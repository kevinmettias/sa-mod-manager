
    #[test]
    fn a_version_requirement_reads_the_chosen_providers_version()
    {
        // The version check took the first library row declaring the
        // dependency id (sorted by mod id), not the provider chosen for it:
        // a disabled old copy's 1.0.0 was compared although the enabled
        // provider supplies 2.0.0 (and the reverse hid a real mismatch).
        let root = fixture_root();
        let fixture = DeclaredFixture {
            metadata_id: "app",
            format: "fabric",
            depends: &[],
            versioned_depends: &[("librarymod", ">=2.0")],
            breaks: &[],
        };
        write_mod_fixture(&root, "app", &fixture);
        write_mod(&root, "alpha", "librarymod", ModLinks { depends: &[], breaks: &[] });
        write_mod(&root, "zeta", "librarymod", ModLinks { depends: &[], breaks: &[] });
        let zeta = state_directory(&root).join("mods").join("zeta").join("mod.json");
        let mut config: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&zeta).fixture("read")).fixture("parse");
        config["package_metadata"][0]["version"] = serde_json::json!("2.0.0");
        write_json(&zeta, &config);
        write_profile_row(&root, "app", ProfileRowState::Enabled);
        write_profile_row(&root, "alpha", ProfileRowState::Disabled);
        write_profile_row(&root, "zeta", ProfileRowState::Enabled);

        let requirements = collect_declared_requirements(&root, "test").fixture("collect");
        let row = requirements
            .iter()
            .find(|requirement| requirement.dependency == "librarymod")
            .fixture("requirement row");
        assert_eq!(row.provider.as_deref(), Some("zeta"));
        assert_eq!(row.provider_version.as_deref(), Some("2.0.0"), "the chosen provider's version"); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert_eq!(row.status, DECLARED_STATUS_SATISFIED);
        crate::test_support::remove_fixture_tree(&root);
    }
