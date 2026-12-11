
    #[test]
    fn binary_copies_are_compared_for_identity()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-conflict-binary-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let old_root = root.join("old");
        let new_root = root.join("new");
        fs::create_dir_all(&old_root).expect("create fixture");
        fs::create_dir_all(&new_root).expect("create fixture");
        fs::write(old_root.join("probe.asi"), b"abcdef").expect("write fixture");
        fs::write(new_root.join("probe.asi"), b"abcdef").expect("write fixture");
        fs::write(old_root.join("other.asi"), b"abcdea").expect("write fixture");
        fs::write(new_root.join("other.asi"), b"abcdez").expect("write fixture");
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
        let providers = ["old".to_string(), "new".to_string()];

        let same = provider_differences(&mods, "probe.asi", &providers, "new");
        assert_eq!(same[1].comparison, "identical");
        assert!(all_copies_are_identical(&same));

        let differing = provider_differences(&mods, "other.asi", &providers, "new");
        assert_eq!(differing[1].comparison, "binary");
        assert!(!all_copies_are_identical(&differing));
        fs::remove_dir_all(&root).expect("remove fixture");
    }
