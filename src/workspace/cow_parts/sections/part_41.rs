
    #[test]
    fn a_mod_disabled_in_its_own_config_stays_out_of_the_environment()
    {
        // A run deploys nothing from a mod whose mod.json says enabled:false.
        // The run plan an environment is built from checked only the review
        // gate, so the environment received that mod's files anyway.
        let root = fixture();
        let config_path = state_directory(&root).join("mods").join("m").join("mod.json");
        let mut config: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&config_path).fixture("read config"))
                .fixture("parse config");
        config["enabled"] = serde_json::Value::Bool(false);
        fs::write(&config_path, config.to_string()).fixture("write config");

        build_environment(&root, "p").fixture("build");

        let environment = environment_root(&root, "p");
        assert!(!environment.join("data").join("mod.dat").exists());
        assert!(!environment.join("data").join("new.dat").exists());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
