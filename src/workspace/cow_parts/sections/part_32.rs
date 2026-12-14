
    #[test]
    fn clone_mode_isolates_writes_from_the_base()
    {
        let root = fixture();
        let base = root.join("models").join("bar.img");
        let original = fs::read(&base).fixture("read base");
        let report = build_environment_with_options(
            &root,
            "p",
            CowBuildOptions {
                hardlink: false,
                hash_links: false,
                clone: true,
                force: ForceMode::Unforced,
            },
        )
        .fixture("build");
        assert_eq!(
            report.stats.base.linked, 0,
            "clone mode must not leave hardlinks"
        );
        // Block cloning is used where the volume supports it; otherwise the
        // asset is copied. Either way the environment must not share an inode.
        let status = environment_status(&root, "p").fixture("status");
        assert!(status.write_isolated);
        let environment_file = environment_root(&root, "p")
            .join("models")
            .join("bar.img");
        assert!(environment_file.is_file());
        // Writing through the environment must not reach the base file.
        fs::write(&environment_file, vec![SAMPLE_NINE_BYTE; SAMPLE_PAGE_BYTES]).fixture("write through environment");
        assert_eq!(fs::read(&base).fixture("read base"), original);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
