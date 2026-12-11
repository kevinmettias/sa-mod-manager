
    #[test]
    fn scans_save_slots_and_ignores_other_files()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-saves-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("the test fixture is created before this assertion reads it");
        fs::write(root.join("GTASAsf2.b"), b"save")
            .expect("the test fixture is created before this assertion reads it");
        fs::write(root.join("notes.txt"), b"x")
            .expect("the test fixture is created before this assertion reads it");

        let saves = scan_saves(&root).expect("scan the fixture");
        assert_eq!(saves.len(), 1);
        assert_eq!(saves[0].name, "GTASAsf2.b");
        assert_eq!(saves[0].slot, Some(SAMPLE_SLOT));

        fs::remove_dir_all(&root).expect("remove the test fixture");
    }
