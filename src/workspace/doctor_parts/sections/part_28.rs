
    #[test]
    fn library_bootstrap_providers_name_the_imported_mod()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-providers-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = root.join("library").join("shv").join("source");
        fs::create_dir_all(&source).expect("create fixture");
        fs::write(source.join("ScriptHookV.dll"), b"dll").expect("write fixture");
        let dir = state_directory(&root).join("mods").join("shv");
        fs::create_dir_all(&dir).expect("create fixture");
        fs::write(
            dir.join("mod.json"),
            format!(
                r#"{{"version":1,"id":"shv","package":"x","source_root":"{}","enabled":true,"install_roots":[]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");

        let providers = super::library_bootstrap_providers(&root, &["ScriptHookV.dll"]);
        assert_eq!(providers, vec![("shv".to_string(), "scripthookv.dll".to_string())]);
        assert!(super::library_bootstrap_providers(&root, &["version.dll"]).is_empty());
        remove_fixture(&root);
    }
