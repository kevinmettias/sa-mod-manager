
    #[test]
    fn hash_links_records_and_verifies_hardlinked_base_files()
    {
        let root = fixture();
        let report = build_environment_with_options(
            &root,
            "p",
            CowBuildOptions {
                hardlink: true,
                hash_links: true,
                clone: false,
            },
        )
        .expect("build");
        assert!(report.stats.base.linked >= 1);
        let manifest = read_manifest(&root, "p")
            .expect("manifest")
            .expect("written manifest");
        let linked = manifest
            .base
            .iter()
            .find(|entry| entry.path.ends_with("bar.img"))
            .expect("linked image");
        assert_eq!(linked.kind, "link");
        assert!(
            linked.sha256.is_some(),
            "--hash-links records a hash for hardlinked files"
        );
        assert!(verify_environment(&root, "p").expect("verify").ok);
        // An in-place write through the environment reaches the shared inode.
        fs::write(
            environment_root(&root, "p").join("models").join("bar.img"),
            vec![SAMPLE_NINE_BYTE; SAMPLE_PAGE_BYTES],
        )
        .expect("tamper link");
        let verify = verify_environment(&root, "p").expect("verify");
        assert!(!verify.ok);
        assert!(verify.changed.iter().any(|path| path.ends_with("bar.img")));
        fs::remove_dir_all(&root).expect("remove fixture");
    }
