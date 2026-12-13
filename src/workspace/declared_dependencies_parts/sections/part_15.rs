
    #[test]
    fn a_version_predicate_decides_whether_the_provider_satisfies()
    {
        let root = fixture_root();
        let fixture = DeclaredFixture {
            metadata_id: "app",
            format: "fabric",
            depends: &[],
            versioned_depends: &[
                ("librarymod", ">=1.0"),
                ("librarymod", ">=2.0"),
                ("librarymod", "git"),
            ],
            breaks: &[],
        };
        write_mod_fixture(&root, "app", &fixture);
        write_mod(&root, "library", "librarymod", ModLinks { depends: &[], breaks: &[] });
        write_profile_row(&root, "app", ProfileRowState::Enabled);
        write_profile_row(&root, "library", ProfileRowState::Enabled);
        let requirements = collect_declared_requirements(&root, "test").fixture("collect");
        let status_for = |predicate: &str| -> &str {
            &requirements
                .iter()
                .find(|requirement| requirement.version.as_deref() == Some(predicate))
                .fixture("versioned requirement")
                .status
        };
        assert_eq!(status_for(">=1.0"), DECLARED_STATUS_SATISFIED);
        assert_eq!(
            status_for(">=2.0"),
            DECLARED_STATUS_VERSION_MISMATCH,
            "the provider's 1.0.0 does not satisfy >=2.0"
        );
        assert_eq!(
            status_for("git"),
            DECLARED_STATUS_SATISFIED,
            "a predicate that cannot be compared is not a mismatch"
        );
        let mismatch = requirements
            .iter()
            .find(|requirement| requirement.version.as_deref() == Some(">=2.0"))
            .fixture("mismatch row");
        assert_eq!(mismatch.provider_version.as_deref(), Some("1.0.0")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        crate::test_support::remove_fixture_tree(&root);
    }
