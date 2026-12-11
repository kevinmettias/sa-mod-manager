
    #[test]
    fn identical_originals_share_one_backup_store_copy()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-backup-dedupe-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let original = root.join("handling.cfg");
        fs::write(&original, b"same payload").expect("write fixture");
        let backup_a = root.join("backups").join("a").join("handling.cfg");
        let backup_b = root.join("backups").join("b").join("handling.cfg");
        fs::create_dir_all(backup_a.parent().expect("parent")).expect("create fixture");
        fs::create_dir_all(backup_b.parent().expect("parent")).expect("create fixture");

        let hash_a = backup_original(&original, &backup_a, &root).expect("first backup");
        let hash_b = backup_original(&original, &backup_b, &root).expect("second backup");
        assert_eq!(hash_a, hash_b);
        assert_eq!(fs::read(&backup_a).expect("read backup"), fs::read(&backup_b).expect("read backup"));
        let store_files = collect_files_recursive(&root.join(".sa-mod-manager").join("backup-store"))
            .expect("store exists");
        assert_eq!(store_files.len(), 1, "one store copy for identical content");
        fs::remove_dir_all(&root).expect("remove fixture");
    }
