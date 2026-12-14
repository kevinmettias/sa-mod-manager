
    #[test]
    fn cleanup_removes_a_folder_the_run_created_even_for_a_blocked_file()
    {
        // The copy creates every destination folder up front; a file then
        // blocked (save data is never deployed) left its new folder behind,
        // because rollback only removed folders above files it removed.
        let game_root = test_root("run_removes_created_dir");
        single_payload_mod(&game_root, &[("a.txt", b"a"), ("newdir/GTASAsf1.b", b"save")]);

        let journal = materialize_profile_for_run(&game_root, "default").fixture("run");
        assert!(!game_root.join("modloader").join("m").join("newdir").join("GTASAsf1.b").exists());
        crate::planning::rollback_journal(&journal, &game_root).fixture("clean up");

        assert!(
            !game_root.join("modloader").join("m").join("newdir").exists(),
            "a folder the run created is removed"
        );
        assert!(!game_root.join("modloader").exists(), "so is every folder above it the run created");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn a_run_repeated_within_one_second_still_restores_the_original()
    {
        // prepare -> cleanup -> prepare can happen within one second from a
        // script or a host. The second run must journal its own backup of
        // the original rather than inherit the first run's transaction.
        let game_root = test_root("run_same_second");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(source.join("payload").join("a.txt"), b"modded").fixture("write fixture");
        let destination = game_root.join("modloader").join("m");
        fs::create_dir_all(&destination).fixture("create fixture");
        fs::write(destination.join("a.txt"), b"original").fixture("write fixture");
        let config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("m")
            .join("mod.json");
        write_test_mod_config(
            &config,
            "m",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/m",
            },
        );
        write_profile_entries(
            &game_root,
            &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );

        let first = materialize_profile_for_run(&game_root, "default").fixture("first run");
        crate::planning::rollback_journal(&first, &game_root).fixture("clean up the first run");
        let second = materialize_profile_for_run(&game_root, "default").fixture("second run");
        assert_ne!(first, second, "each run has its own journal");
        assert_eq!(fs::read(destination.join("a.txt")).fixture("read"), b"modded");
        crate::planning::rollback_journal(&second, &game_root).fixture("clean up the second run");
        assert_eq!(
            fs::read(destination.join("a.txt")).fixture("read restored"),
            b"original",
            "cleanup of the second run restores the original"
        );
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    struct TestModConfigRoot<'a>
    {
        source: &'a str,
        target: &'a str,
    }

    fn write_test_mod_config(
        path: &Path,
        id: &str,
        source_root: &Path,
        root: TestModConfigRoot<'_>,
    )
    {
        if let Some(parent) = path.parent()
        {
            fs::create_dir_all(parent).fixture("the test fixture is created before this assertion reads it");
        }
        let text = format!(
            concat!(
                "{{\n",
                "  \"version\": 1,\n",
                "  \"id\": \"{}\",\n",
                "  \"package\": \"{}\",\n",
                "  \"source_root\": \"{}\",\n",
                "  \"enabled\": true,\n",
                "  \"install_roots\": [\n",
                "    {{\n",
                "      \"source\": \"{}\",\n",
                "      \"target\": \"{}\",\n",
                "      \"kind\": \"modloader\",\n",
                "      \"enabled\": true\n",
                "    }}\n",
                "  ]\n",
                "}}\n"
            ),
            json_escape(id),
            json_escape(&source_root.display().to_string()),
            json_escape(&source_root.display().to_string()),
            json_escape(root.source),
            json_escape(root.target)
        );
        fs::write(path, text).fixture("the test fixture is created before this assertion reads it");
    }

    fn write_test_profile(game_root: &Path, first_config: &Path, second_config: &Path)
    {
        write_profile_entries(
            game_root,
            &[
                test_profile_entry("first", TestModState::Enabled, FIRST_LOAD_ORDER, first_config),
                test_profile_entry("second", TestModState::Enabled, SECOND_LOAD_ORDER, second_config),
            ],
        );
    }

    #[test]
    fn a_code_page_ini_still_selects_the_profiles_modloader_profile()
    {
        // The run writes its managed section into modloader.ini in the file's
        // own code page. Read back only as UTF-8, a CP1251 ini with a Cyrillic
        // folder name hid that section, and the game was launched on the
        // player's own ModLoader profile, without the run's priorities.
        let game_root = test_root("code_page_launch_profile");
        let modloader = game_root.join("modloader");
        fs::create_dir_all(&modloader).fixture("create fixture");
        let mut ini: Vec<u8> = b"[Folder.Config]\r\nProfile = Default\r\n\r\n[Profiles.SAMM_default.Priority]\r\n".to_vec();
        // literal: allow: the fixture bytes are a Cyrillic folder name as CP1251 writes it
        ini.extend([0xCC, 0xEE, 0xE9, b' ', 0xEC, 0xEE, 0xE4]);
        ini.extend(b" = 80\r\n");
        fs::write(modloader.join("modloader.ini"), &ini).fixture("write fixture");

        assert_eq!(modloader_run_profile(&game_root, "default").as_deref(), Some("SAMM_default"));
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn a_run_left_for_a_manual_launch_names_the_modloader_argument_it_needs()
    {
        // `prepare-run` without --launch or --activate wrote the profile's
        // ModLoader section (priorities, IgnoreMods) and said only "launch the
        // game". Started from Steam or its own exe, ModLoader kept its active
        // profile, and none of the run's ModLoader settings applied.
        for activation in [Activation::LeaveInactive, Activation::Activate]
        {
            let game_root = test_root("manual_launch_modprof");
            single_payload_mod(&game_root, &[("a.dff", b"a")]);
            let options = PrepareRunOptions {
                activate: matches!(activation, Activation::Activate),
                ..Default::default()
            };

            let prepared = prepare_run(&game_root, "default", options).fixture("prepare");

            let managed = modloader_managed_profile_name("default");
            let needed = match activation
            {
                Activation::LeaveInactive => vec!["-modprof".to_string(), managed],
                Activation::Activate => Vec::new(),
            };
            assert_eq!(prepared.modloader_launch_args, needed);
            let journal = PathBuf::from(&prepared.journal);
            crate::planning::rollback_journal(&journal, &game_root).fixture("clean up");
            remove_directory_if_exists(&game_root).fixture("remove fixture");
        }
    }

    fn write_profile_entries(game_root: &Path, entries: &[ProfileModEntry])
    {
        let profile_path = game_root
            .join(".sa-mod-manager")
            .join("profiles")
            .join("default.json");
        let profile = ProfileJson {
            name: "default".to_string(),
            mods: entries.to_vec(),
            ..Default::default()
        };
        write_profile_json_file(&profile_path, game_root, &profile).fixture("the test fixture is created before this assertion reads it");
    }

    enum TestModState
    {
        Enabled,
        Disabled,
    }

    impl TestModState
    {
        fn as_bool(self) -> bool
        {
            return matches!(self, Self::Enabled);
        }
    }

    fn test_profile_entry(
        id: &str,
        state: TestModState,
        load_order: i32,
        config: &Path,
    ) -> ProfileModEntry
    {
        return ProfileModEntry {
            id: id.to_string(),
            enabled: state.as_bool(),
            load_order,
            config: config.to_path_buf(),
            ..Default::default()
        };
    }

    fn test_root(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&root).fixture("the test fixture is created before this assertion reads it");
        // Materialization now requires a real-looking GTA install; give the
        // temp root the executable ensure_gta_install checks for.
        fs::write(root.join("gta_sa.exe"), b"").fixture("the test fixture is created before this assertion reads it");
        return root;
    }

    fn remove_directory_if_exists(path: &Path) -> Result<(), AppError>
    {
        if path.exists()
        {
            fs::remove_dir_all(path)?;
        }
        return Ok(());
    }
