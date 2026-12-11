
    fn fixture() -> PathBuf
    {
        let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-cow-{}-{}-{}",
            std::process::id(),
            unix_now(),
            unique
        ));
        fs::create_dir_all(root.join("models")).expect("create models");
        fs::create_dir_all(root.join("data")).expect("create data");
        fs::create_dir_all(root.join("modloader")).expect("create modloader");
        fs::write(
            root.join("modloader").join("modloader.ini"),
            "[Folder.Config]\nProfile = Default\n",
        )
        .expect("write modloader ini");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
        fs::write(root.join("models").join("bar.img"), vec![SAMPLE_SEVEN_BYTE; SAMPLE_PAGE_BYTES])
            .expect("write img");
        fs::write(root.join("data").join("base.dat"), b"base").expect("write base");
        let source = state_directory(&root).join("library").join("m").join("source");
        fs::create_dir_all(source.join("payload")).expect("create payload");
        fs::write(source.join("payload").join("mod.dat"), b"modded").expect("write mod");
        fs::write(source.join("payload").join("new.dat"), b"new").expect("write new");
        let config_path = state_directory(&root).join("mods").join("m").join("mod.json");
        fs::create_dir_all(config_path.parent().expect("config parent")).expect("create mod dir");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"m","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"payload","target":"data","kind":"modloader","enabled":true,"optional":false}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write config");
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile.mods.push(ProfileModEntry {
            id: "m".to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: config_path,
            root_overrides: BTreeMap::new(),
        });
        write_profile_json(&root, &profile).expect("write profile");
        return root;
    }
