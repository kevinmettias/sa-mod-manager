
    #[test]
    fn recipe_digest_ignores_entry_order_but_not_content()
    {
        let entry = |path: &str, sha: &str| CowEntry {
            path: path.to_string(),
            kind: "overlay".to_string(),
            bytes: SAMPLE_FILE_BYTES,
            modified_unix: 1,
            nlink: None,
            sha256: Some(sha.to_string()),
            mod_id: Some("m".to_string()),
        };
        let first = vec![entry("a.dat", "sha256:aa"), entry("b.dat", "sha256:bb")];
        let mut reordered = first.clone();
        reordered.reverse();
        assert_eq!(
            recipe_digest(Some("sha256:profile"), None, &[], &first),
            recipe_digest(Some("sha256:profile"), None, &[], &reordered)
        );
        let changed = vec![entry("a.dat", "sha256:aa"), entry("b.dat", "sha256:cc")];
        assert_ne!(
            recipe_digest(Some("sha256:profile"), None, &[], &first),
            recipe_digest(Some("sha256:profile"), None, &[], &changed)
        );
        assert_ne!(
            recipe_digest(Some("sha256:profile"), None, &[], &first),
            recipe_digest(Some("sha256:other"), None, &[], &first)
        );
        assert_ne!(
            recipe_digest(Some("sha256:profile"), Some("gta-sa:sa-1.0:1.0 US"), &[], &first),
            recipe_digest(Some("sha256:profile"), Some("gta-sa:sa-1.01:1.01 EU"), &[], &first)
        );
    }
