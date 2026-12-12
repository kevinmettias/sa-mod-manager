
    #[test]
    fn an_overlay_replaces_a_base_file_spelled_in_another_case()
    {
        // The game ships data/Mod.dat; the mod places data/mod.dat. On a
        // case-insensitive file system that is one file, and the overlay
        // replaced it, but the manifest kept the base entry beside the
        // overlay, so every verify reported the file as changed.
        let root = fixture();
        fs::write(root.join("data").join("Mod.dat"), b"vanilla").fixture("write base");

        build_environment(&root, "p").fixture("build");
        let report = verify_environment(&root, "p").fixture("verify");

        assert!(report.changed.is_empty(), "changed: {:?}", report.changed);
        assert!(report.unexpected.is_empty(), "unexpected: {:?}", report.unexpected);
        assert!(report.ok, "{report:?}");
        let manifest = read_manifest(&root, "p").fixture("read").fixture("manifest");
        assert!(
            manifest
                .base
                .iter()
                .all(|entry| !entry.path.eq_ignore_ascii_case("data/mod.dat")),
            "the overlay owns the path"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
