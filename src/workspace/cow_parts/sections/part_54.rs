
    /// The `ModLoader` folder the second fixture mod installs into.
    const CAR_FOLDER: &str = "200_car";
    /// The second fixture mod's place in the load order, after `m`.
    const CAR_LOAD_ORDER: i32 = 200;

    #[test]
    fn refreshing_after_disabling_a_modloader_mod_makes_the_environment_current()
    {
        // `environment refresh` re-rendered modloader.ini for a disabled mod
        // but never recorded the profile it rendered: the environment stayed
        // stale and its launch refused ("the profile changed since it was
        // built"). Nor did the ini switch the mod off: its folder, copied
        // into the environment at build, kept loading. Disabling a ModLoader
        // mod is what the refresh is for.
        let root = fixture();
        add_car_mod(&root, Enabled::Yes);
        build_environment(&root, "p").fixture("build");
        set_car_enabled(&root, Enabled::No);
        assert!(environment_status(&root, "p").fixture("status").stale, "disabling changes the profile");

        let refreshed = refresh_environment_modloader(&root, "p").fixture("refresh");
        let ini = fs::read_to_string(environment_root(&root, "p").join("modloader").join("modloader.ini"))
            .fixture("read the environment ini");

        assert_eq!(refreshed.rebuild_reason, None, "the environment holds everything the profile places");
        assert!(!environment_status(&root, "p").fixture("status").stale, "current once refreshed");
        let ignored = ini.split("[Profiles.SAMM_p.IgnoreMods]").nth(1).unwrap_or_default();
        assert!(ignored.lines().any(|line| line.trim() == CAR_FOLDER), "{ini}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    /// Switch the `car` mod on or off in the profile.
    fn set_car_enabled(root: &Path, enabled: Enabled)
    {
        let path = state_directory(root).join("profiles").join("p.json");
        let mut profile = read_profile_json(&path).fixture("read profile");
        for member in profile.mods.iter_mut().filter(|member| member.id == "car")
        {
            member.enabled = enabled == Enabled::Yes;
        }
        write_profile_json(root, &profile).fixture("toggle car");
    }

    #[test]
    fn refreshing_after_adding_a_mod_keeps_the_environment_stale()
    {
        // A mod added since the build has no files in the environment; only
        // a rebuild copies them, so a refresh must not call it current.
        let root = fixture();
        build_environment(&root, "p").fixture("build");
        add_car_mod(&root, Enabled::Yes);

        let refreshed = refresh_environment_modloader(&root, "p").fixture("refresh");

        assert!(refreshed.rebuild_reason.is_some(), "a rebuild is needed");
        assert!(environment_status(&root, "p").fixture("status").stale, "the added mod is missing");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    /// Whether a fixture mod is enabled in the profile.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Enabled
    {
        Yes,
        No,
    }

    /// Add a second mod, `car`, whose one model installs into its own
    /// `ModLoader` folder.
    fn add_car_mod(root: &Path, enabled: Enabled)
    {
        let source = state_directory(root).join("library").join("car").join("source");
        fs::create_dir_all(source.join("Car")).fixture("create car payload");
        fs::write(source.join("Car").join("car.dff"), b"dff").fixture("write car model");
        let config_path = state_directory(root).join("mods").join("car").join("mod.json");
        fs::create_dir_all(config_path.parent().fixture("config parent")).fixture("create car mod dir");
        let escaped_source = source.display().to_string().replace('\\', "\\\\");
        let config = format!(
            r#"{{"version":1,"id":"car","package":"car.zip","source_root":"{escaped_source}","enabled":true,"install_roots":[{{"source":"Car","target":"modloader/{CAR_FOLDER}","kind":"modloader","enabled":true,"optional":false}}]}}"#
        );
        fs::write(&config_path, config).fixture("write car config");
        let path = state_directory(root).join("profiles").join("p.json");
        let mut profile = read_profile_json(&path).fixture("read profile");
        profile.mods.push(ProfileModEntry {
            id: "car".to_string(),
            enabled: enabled == Enabled::Yes,
            load_order: CAR_LOAD_ORDER,
            config: config_path,
            root_overrides: BTreeMap::new(),
        });
        write_profile_json(root, &profile).fixture("add car to the profile");
    }
