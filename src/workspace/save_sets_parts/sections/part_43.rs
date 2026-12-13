    /// The two save slots the fixture marks read-only.
    const SAMPLE_READ_ONLY_SAVES: [&str; 2] = ["GTASAsf1.b", "GTASAsf2.b"];

    #[test]
    fn a_restore_replaces_and_removes_saves_marked_read_only()
    {
        // Players mark saves read-only to keep them from being overwritten.
        // Windows refuses to replace or delete a read-only file, so restoring
        // a revision over them, or taking out a save it does not hold, failed
        // half way through the folder.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-set-read-only-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let save_root = root.join("saves");
        let object = root.join("object");
        fs::create_dir_all(&save_root).fixture("create fixture");
        fs::write(&object, b"snapshot").fixture("write object");
        let kept = save_root.join("GTASAsf1.b");
        let extra = save_root.join("GTASAsf2.b");
        for name in SAMPLE_READ_ONLY_SAVES
        {
            let path = save_root.join(name);
            fs::write(&path, b"current").fixture("write save");
            let mut permissions = fs::metadata(&path).fixture("metadata").permissions();
            permissions.set_readonly(true);
            fs::set_permissions(&path, permissions).fixture("mark read-only");
        }
        let size = fs::metadata(&object).fixture("object size").len();
        let manifest = SaveRootManifest {
            label: "saves".to_string(),
            files: vec![SaveFileManifest {
                path: "GTASAsf1.b".to_string(),
                sha256: sha256_file(&object).fixture("hash"),
                bytes: size,
            }],
            total_bytes: size,
        };

        replace_root_from_sources(&save_root, &manifest, |_| object.clone()).fixture("restore");

        assert_eq!(fs::read(&kept).fixture("read restored"), b"snapshot");
        assert!(!extra.exists(), "a save the revision does not hold is removed");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
