
    fn fixture() -> PathBuf
    {
        // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
        let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-cow-{}-{}-{}",
            std::process::id(),
            unix_now(),
            unique
        ));
        fs::create_dir_all(root.join("models")).fixture("create models");
        fs::create_dir_all(root.join("data")).fixture("create data");
        fs::create_dir_all(root.join("modloader")).fixture("create modloader");
        fs::write(
            root.join("modloader").join("modloader.ini"),
            "[Folder.Config]\nProfile = Default\n",
        )
        .fixture("write modloader ini");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        fs::write(root.join("models").join("bar.img"), vec![SAMPLE_SEVEN_BYTE; SAMPLE_PAGE_BYTES])
            .fixture("write img");
        fs::write(root.join("data").join("base.dat"), b"base").fixture("write base");
        let source = state_directory(&root).join("library").join("m").join("source");
        fs::create_dir_all(source.join("payload")).fixture("create payload");
        fs::write(source.join("payload").join("mod.dat"), b"modded").fixture("write mod");
        fs::write(source.join("payload").join("new.dat"), b"new").fixture("write new");
        let config_path = state_directory(&root).join("mods").join("m").join("mod.json");
        fs::create_dir_all(config_path.parent().fixture("config parent")).fixture("create mod dir");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"m","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"payload","target":"data","kind":"modloader","enabled":true,"optional":false}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write config");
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
        write_profile_json(&root, &profile).fixture("write profile");
        return root;
    }
