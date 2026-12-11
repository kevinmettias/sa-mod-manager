
    #[test]
    fn provider_differences_report_the_lines_each_copy_sets()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-conflict-diff-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let old_root = root.join("old");
        let new_root = root.join("new");
        fs::create_dir_all(&old_root).expect("create fixture");
        fs::create_dir_all(&new_root).expect("create fixture");
        fs::write(
            old_root.join("alsoft.ini"),
            "# old copy\nformat=int16\n[general]\nshared=1\n",
        )
        .expect("write fixture");
        fs::write(
            new_root.join("alsoft.ini"),
            "# new copy\nformat=float32\n[general]\nshared=1\n",
        )
        .expect("write fixture");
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
                source_root: new_root,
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
        assert_eq!(differences[0].role, "winner");
        assert_eq!(differences[0].mod_id, "new");
        let loser = &differences[1];
        assert_eq!(loser.mod_id, "old");
        assert_eq!(loser.comparison, "text");
        assert!(
            loser
                .winner_lines
                .iter()
                .any(|line| line.text == "format=float32")
        );
        assert!(
            loser
                .loser_lines
                .iter()
                .any(|line| line.text == "format=int16")
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }
