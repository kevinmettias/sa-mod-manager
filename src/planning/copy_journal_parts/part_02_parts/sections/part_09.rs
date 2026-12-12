

    #[test]
    fn runtime_layer_files_are_protected_at_copy_time()
    {
        assert!(is_protected_runtime_file(Path::new("bin/dinput8.dll")));
        assert!(is_protected_runtime_file(Path::new("ScriptHookV/vorbisFile.dll")));
        assert!(is_protected_runtime_file(Path::new("GTA5.exe")));
        assert!(!is_protected_runtime_file(Path::new("NativeTrainer.asi")));
        assert!(!is_protected_runtime_file(Path::new("menyooStuff/config.xml")));

        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-guard-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
        assert!(matches!(
            protected_file_kind(Path::new("saves/SGTA400"), &root.join("saves").join("SGTA400"), &root),
            Some(ProtectedFileKind::SaveData)
        ));
        assert!(protected_file_kind(Path::new("plugins/thing.asi"), &root.join("plugins").join("thing.asi"), &root).is_none());
        fs::remove_dir_all(&root).expect("remove fixture");
    }
