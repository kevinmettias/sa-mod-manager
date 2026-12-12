
    #[test]
    fn byte_identical_copies_are_classified_as_identical()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-conflict-same-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let old_root = root.join("old");
        let new_root = root.join("new");
        fs::create_dir_all(&old_root).fixture("create fixture");
        fs::create_dir_all(&new_root).fixture("create fixture");
        let contents = "# shared copy\nformat=int16\n[general]\nshared=1\n";
        fs::write(old_root.join("alsoft.ini"), contents).fixture("write fixture");
        fs::write(new_root.join("alsoft.ini"), contents).fixture("write fixture");
        let root_json = || ModInstallRootJson {
            source: ".".to_string(),
            target: ".".to_string(),
            kind: "direct_managed".to_string(),
            enabled: true,
            optional: false,
        };
        let mods = vec![
            IndexedMod {
                id: "old".to_string(),
                skip_files: Vec::new(),
                source_root: old_root,
                roots: vec![root_json()],
            },
            IndexedMod {
                id: "new".to_string(),
                skip_files: Vec::new(),
                source_root: new_root.clone(),
                roots: vec![root_json()],
            },
        ];
        let differences = provider_differences(
            &mods,
            "alsoft.ini",
            &["old".to_string(), "new".to_string()],
            "new",
        );

        assert_eq!(differences.len(), SAMPLE_FILE_COUNT);
        let loser = &differences[1];
        assert_eq!(loser.comparison, "identical");
        assert!(loser.winner_lines.is_empty());
        assert!(loser.loser_lines.is_empty());
        assert!(all_copies_are_identical(&differences));

        // One differing copy makes the target a real line-level conflict.
        fs::write(new_root.join("alsoft.ini"), "# changed\nformat=float32\n").fixture("write");
        let changed = provider_differences(
            &mods,
            "alsoft.ini",
            &["old".to_string(), "new".to_string()],
            "new",
        );
        assert_eq!(changed[1].comparison, "text");
        assert!(!all_copies_are_identical(&changed));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
