
    /// Each side of the declared conflict, by mod id.
    const SAMPLE_BREAK_CASES: [(&[&str], &[&str]); 2] =
        [(&["librarymod"], &[]), (&[], &["rivalmod"])];

    #[test]
    fn satisfy_never_enables_a_provider_into_a_declared_conflict()
    {
        // Preflight's warning says "run `deps --satisfy`", and satisfy enabled
        // the provider even though an enabled mod declares a conflict with it
        // (or it with an enabled mod): the warning became a blocker.
        for (rival_breaks, library_breaks) in SAMPLE_BREAK_CASES
        {
            let root = fixture_root();
            write_mod(&root, "app", "app", ModLinks { depends: &["librarymod"], breaks: &[] });
            write_mod(&root, "library", "librarymod", ModLinks { depends: &[], breaks: library_breaks });
            write_mod(&root, "rival", "rivalmod", ModLinks { depends: &[], breaks: rival_breaks });
            write_profile_row(&root, "app", ProfileRowState::Enabled);
            write_profile_row(&root, "library", ProfileRowState::Disabled);
            write_profile_row(&root, "rival", ProfileRowState::Enabled);

            let report = satisfy_declared_dependencies(&root, "test").fixture("satisfy");

            assert!(report.enabled.is_empty(), "{:?}", report.enabled);
            assert_eq!(report.conflicting.len(), 1, "{:?}", report.conflicting);
            let profile = load_profile_for_edit(&root, "test").fixture("read profile");
            assert!(
                profile
                    .mods
                    .iter()
                    .any(|entry| entry.id == "library" && !entry.enabled),
                "the provider stays off"
            );
            assert!(
                collect_declared_requirements(&root, "test")
                    .fixture("recollect")
                    .iter()
                    .all(|requirement| requirement.status != DECLARED_STATUS_CONFLICTING)
            );
            crate::test_support::remove_fixture_tree(&root);
        }
    }
