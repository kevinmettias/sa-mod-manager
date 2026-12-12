
    #[test]
    fn saints_row2_content_hazards_are_reported()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-sr2-hazards-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        fs::write(root.join("SR2_pc.exe"), b"exe").fixture("write fixture");
        let state = state_directory(&root);
        let source_root = state.join("library").join("sr").join("source");
        fs::create_dir_all(source_root.join("mods")).fixture("create fixture");
        fs::write(source_root.join("mods").join("a.xtbl"), b"x").fixture("write fixture");
        fs::create_dir_all(source_root.join("arch")).fixture("create fixture");
        fs::write(source_root.join("arch").join("anims.vpp_pc"), b"vpp")
            .fixture("write fixture");
        fs::write(source_root.join("arch").join("display.ini"), b"[display]")
            .fixture("write fixture");
        fs::create_dir_all(source_root.join("cache")).fixture("create fixture");
        fs::write(source_root.join("cache").join("characters.vpp_pc"), b"vpp")
            .fixture("write fixture");
        let config_dir = state.join("mods").join("sr");
        fs::create_dir_all(&config_dir).fixture("create fixture");
        let config_path = config_dir.join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"sr","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"mods","target":"Mods/MyMod","kind":"direct_managed","enabled":true,"optional":false}},{{"source":"arch","target":".","kind":"direct_managed","enabled":true,"optional":false}},{{"source":"cache","target":"cache","kind":"direct_managed","enabled":true,"optional":false}}]}}"#,
                source_root.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            format!(
                r#"{{"version":1,"name":"p","mods":[{{"id":"sr","enabled":true,"load_order":100,"config":"{}"}}]}}"#,
                config_path.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");

        let warnings = collect_saints_row_warnings(&root, "p").fixture("warnings");
        assert!(warnings.iter().any(|line| line.contains("Juiced")));
        assert!(warnings.iter().any(|line| line.contains(".vpp_pc")));
        // Nested archives (Remastered cache/, SR3 packfiles/) count too.
        assert!(warnings
            .iter()
            .any(|line| line.contains("characters.vpp_pc")));
        assert!(warnings.iter().any(|line| line.contains("display.ini")));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
