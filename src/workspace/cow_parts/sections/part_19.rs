
    #[test]
    fn recipe_is_stable_across_isolation_modes()
    {
        let root = fixture();
        let isolated = build_environment(&root, "p").fixture("isolated build");
        delete_environment(&root, "p").fixture("delete");
        let copied = build_environment_with_options(
            &root,
            "p",
            CowBuildOptions {
                hardlink: false,
                hash_links: false,
                clone: false,
                force: ForceMode::Unforced,
            },
        )
        .fixture("copy build");
        assert!(isolated.recipe_sha256.starts_with("sha256:"));
        assert_eq!(
            isolated.recipe_sha256, copied.recipe_sha256,
            "the recipe describes the content, not the storage mode"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
