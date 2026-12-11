/// Fixture values: the ModLoader ordering under judgment is what these name.
const FIRST_LOAD_ORDER: i32 = 100;
const SECOND_LOAD_ORDER: i32 = 200;
const THIRD_LOAD_ORDER: i32 = 300;
const SAMPLE_ORDER_LEN: usize = 3;
/// A CRLF check compares adjacent bytes.
const PAIR_WINDOW: usize = 2;

    #[test]
    fn priority_solver_puts_proper_fixes_after_rosa()
    {
        let mods = vec![
            BTreeSet::from(["Proper Fixes".to_string()]),
            BTreeSet::from(["Unrelated".to_string()]),
            BTreeSet::from(["RoSA Project Evolved".to_string()]),
        ];
        let constraints = [super::PriorityConstraint {
            id: "test-priority".to_string(),
            above_contains: "proper fixes".to_string(),
            below_contains: "rosa".to_string(),
        }];
        let order = super::solve_folder_order_with(&mods, &constraints)
            .expect("constraints are satisfiable");
        let position = |needle: &str| {
            order
                .iter()
                .position(|folder: &String| folder.eq_ignore_ascii_case(needle))
                .expect("folder is present")
        };
        assert!(position("Proper Fixes") > position("RoSA Project Evolved"));
        assert_eq!(order.len(), SAMPLE_ORDER_LEN);
    }

    #[test]
    fn priority_solver_without_constraints_preserves_load_order()
    {
        let mods = vec![
            BTreeSet::from(["First".to_string()]),
            BTreeSet::from(["Second".to_string()]),
        ];
        assert_eq!(
            super::solve_folder_order_with(&mods, &[]).expect("no constraints"),
            vec!["First".to_string(), "Second".to_string()]
        );
    }

    #[test]
    fn materialize_writes_modloader_priorities_from_load_order()
    {
        let game_root = test_root("materialize_ml_priorities");
        let early_source = game_root.join("sources").join("early");
        let late_source = game_root.join("sources").join("late");
        let early_config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("early")
            .join("mod.json");
        let late_config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("late")
            .join("mod.json");
        fs::create_dir_all(early_source.join("payload")).expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(late_source.join("payload")).expect("the test fixture is created before this assertion reads it");
        fs::write(early_source.join("payload").join("left.dff"), "e").expect("the test fixture is created before this assertion reads it");
        fs::write(late_source.join("payload").join("right.dff"), "l").expect("the test fixture is created before this assertion reads it");

        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        // Each mod is sandboxed in its own modloader/<folder>; on disk they never
        // collide, so only the written priority can order them.
        write_test_mod_config(
            &early_config,
            "early",
            &early_source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/early_mod",
            },
        );
        write_test_mod_config(
            &late_config,
            "late",
            &late_source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/late_mod",
            },
        );
        write_profile_entries(
            &game_root,
            &[
                test_profile_entry("late", TestModState::Enabled, SECOND_LOAD_ORDER, &late_config),
                test_profile_entry("early", TestModState::Enabled, FIRST_LOAD_ORDER, &early_config),
            ],
        );

        let journal = materialize_profile_for_run(&game_root, "default").expect("the test fixture is created before this assertion reads it");

        let ini = fs::read_to_string(game_root.join("modloader").join("modloader.ini")).expect("the test fixture is created before this assertion reads it");
        // Later load order -> higher ModLoader priority (wins at runtime, where
        // the run's -modprof profile applies, not the untouched active one).
        let priorities = crate::planning::read_modloader_priorities_for_profile(&game_root, "default").expect("the test fixture is created before this assertion reads it");
        assert!(
            priorities.for_folder("late_mod") > priorities.for_folder("early_mod"),
            "later mod must get higher ModLoader priority; ini was:\n{ini}"
        );
        // Written into a manager-owned native profile that inherits Default.
        assert!(
            ini.contains("[Profiles.SAMM_default.Priority]"),
            "ini was:\n{ini}"
        );
        assert!(
            ini.contains("[Profiles.SAMM_default.Config]"),
            "ini was:\n{ini}"
        );
        assert!(ini.contains("Parents = Default"), "ini was:\n{ini}");
        // That profile is what the run activates via -modprof.
        assert_eq!(
            modloader_run_profile(&game_root, "default").as_deref(),
            Some("SAMM_default")
        );
        // The ini write is journaled, so an ephemeral run's rollback restores it.
        let journal_text = fs::read_to_string(&journal).expect("the test fixture is created before this assertion reads it");
        assert!(
            journal_text.contains("modloader.ini"),
            "ini write should be journaled for rollback"
        );
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn activate_sets_folder_config_profile_without_self_parent()
    {
        let game_root = test_root("materialize_activate");
        let source = game_root.join("sources").join("one");
        let config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("one")
            .join("mod.json");
        fs::create_dir_all(source.join("payload"))
            .expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("payload").join("one.dff"), "1")
            .expect("the test fixture is created before this assertion reads it");
        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        write_test_mod_config(
            &config,
            "one",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/one_mod",
            },
        );
        write_profile_entries(
            &game_root,
            &[test_profile_entry("one", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );

        materialize_profile_for_run_preflighted_with_force(
            &game_root,
            "default",
            Activation::Activate,
            ForceMode::Unforced,
        )
        .expect("the test fixture is created before this assertion reads it");

        let ini = fs::read_to_string(game_root.join("modloader").join("modloader.ini"))
            .expect("the test fixture is created before this assertion reads it");
        assert!(ini.contains("[Folder.Config]"), "ini was:\n{ini}");
        assert!(ini.contains("Profile = SAMM_default"), "ini was:\n{ini}");
        assert!(ini.contains("Parents = Default"), "ini was:\n{ini}");
        assert!(!ini.contains("Parents = SAMM_default"), "self-parent must be avoided");
        remove_directory_if_exists(&game_root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn disabled_modloader_mod_is_written_as_ignoremods()
    {
        let game_root = test_root("materialize_ignoremods");
        let on_source = game_root.join("sources").join("on");
        let off_source = game_root.join("sources").join("off");
        let on_config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("on")
            .join("mod.json");
        let off_config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("off")
            .join("mod.json");
        fs::create_dir_all(on_source.join("payload")).expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(off_source.join("payload")).expect("the test fixture is created before this assertion reads it");
        fs::write(on_source.join("payload").join("left.dff"), "on").expect("the test fixture is created before this assertion reads it");
        fs::write(off_source.join("payload").join("right.dff"), "off").expect("the test fixture is created before this assertion reads it");

        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        write_test_mod_config(
            &on_config,
            "on",
            &on_source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/on_mod",
            },
        );
        write_test_mod_config(
            &off_config,
            "off",
            &off_source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/off_mod",
            },
        );
        write_profile_entries(
            &game_root,
            &[
                test_profile_entry("on", TestModState::Enabled, FIRST_LOAD_ORDER, &on_config),
                // Disabled: its folder should be ignored, not materialized.
                test_profile_entry("off", TestModState::Disabled, SECOND_LOAD_ORDER, &off_config),
            ],
        );
        // A persistent install can leave a disabled mod's folder behind; that is
        // the case IgnoreMods exists for. A folder that was never materialized is
        // covered by `ignoremods_omits_folders_that_are_not_deployed`.
        fs::create_dir_all(game_root.join("modloader").join("off_mod"))
            .expect("the test fixture is created before this assertion reads it");

        materialize_profile_for_run(&game_root, "default").expect("the test fixture is created before this assertion reads it");

        let ini = fs::read_to_string(game_root.join("modloader").join("modloader.ini")).expect("the test fixture is created before this assertion reads it");
        assert!(
            ini.contains("[Profiles.SAMM_default.IgnoreMods]"),
            "ini was:\n{ini}"
        );
        assert!(
            ini.contains("off_mod"),
            "disabled folder should be ignored; ini was:\n{ini}"
        );
        // The disabled folder was pre-existing (a persistent install); the run
        // ignores it rather than treating it as materialized output.
        assert!(game_root.join("modloader").join("off_mod").exists());
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_legacy_encoded_modloader_ini_keeps_the_users_settings()
    {
        // modloader.ini was read as UTF-8 only. One saved in the system code
        // page (a folder name with an accent) failed to read, was treated as
        // absent, and the run wrote a fresh file over it: the user's own
        // profile and IgnoreMods were gone for the session.
        let game_root = test_root("modloader_ini_cp1252");
        let source = game_root.join("sources").join("on");
        fs::create_dir_all(source.join("payload")).expect("create fixture");
        fs::write(source.join("payload").join("left.dff"), "on").expect("write fixture");
        ensure_state(&game_root).expect("create state");
        let config = game_root.join(".sa-mod-manager").join("mods").join("on").join("mod.json");
        write_test_mod_config(
            &config,
            "on",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/on_mod",
            },
        );
        write_profile_entries(
            &game_root,
            &[test_profile_entry("on", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );
        fs::create_dir_all(game_root.join("modloader").join("Carros \u{c7}")).expect("create fixture");
        let ini_path = game_root.join("modloader").join("modloader.ini");
        fs::write(
            &ini_path,
            b"[Folder.Config]\r\nProfile = Mine\r\n\r\n[Profiles.Mine.IgnoreMods]\r\nCarros \xC7\r\n",
        )
        .expect("write a cp1252 ini");

        materialize_profile_for_run(&game_root, "default").expect("run");

        let bytes = fs::read(&ini_path).expect("read ini");
        let contains = |needle: &[u8]| bytes.windows(needle.len()).any(|window| window == needle);
        assert!(contains(b"Profile = Mine\r\n"), "keeps its CRLF lines: {}", String::from_utf8_lossy(&bytes));
        assert!(!bytes.windows(PAIR_WINDOW).any(|pair| pair[1] == b'\n' && pair[0] != b'\r'), "no bare LF");
        assert!(contains(b"[Profiles.Mine.IgnoreMods]"), "{}", String::from_utf8_lossy(&bytes));
        assert!(contains(b"Carros \xC7"), "the name keeps its code page bytes");
        assert!(contains(b"[Profiles.SAMM_default.Priority]"), "{}", String::from_utf8_lossy(&bytes));
        remove_directory_if_exists(&game_root).expect("remove fixture");
    }

    #[test]
    fn a_disabled_modloader_folder_is_ignored_when_no_modloader_mod_is_enabled()
    {
        // The managed section was written only when some enabled mod had a
        // ModLoader priority, and the launch activated it only when it held a
        // Priority section. With the profile's only ModLoader mod disabled
        // (its folder still in modloader/, as an adopted mod's is), nothing
        // was written and ModLoader loaded the disabled folder.
        let game_root = test_root("ignoremods_without_priorities");
        let off_source = game_root.join("sources").join("off");
        fs::create_dir_all(off_source.join("payload")).expect("create fixture");
        fs::write(off_source.join("payload").join("right.dff"), "off").expect("write fixture");
        ensure_state(&game_root).expect("create state");
        let off_config = game_root.join(".sa-mod-manager").join("mods").join("off").join("mod.json");
        write_test_mod_config(
            &off_config,
            "off",
            &off_source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/off_mod",
            },
        );
        write_profile_entries(
            &game_root,
            &[test_profile_entry("off", TestModState::Disabled, FIRST_LOAD_ORDER, &off_config)],
        );
        fs::create_dir_all(game_root.join("modloader").join("off_mod")).expect("create fixture");

        materialize_profile_for_run(&game_root, "default").expect("run");

        let ini = fs::read_to_string(game_root.join("modloader").join("modloader.ini"))
            .expect("the run writes the managed section");
        assert!(ini.contains("[Profiles.SAMM_default.IgnoreMods]"), "ini was:\n{ini}");
        assert!(ini.contains("off_mod"), "ini was:\n{ini}");
        assert_eq!(
            modloader_run_profile(&game_root, "default").as_deref(),
            Some("SAMM_default"),
            "the launch activates the section that ignores it"
        );
        remove_directory_if_exists(&game_root).expect("remove fixture");
    }

    #[test]
    fn ignoremods_omits_folders_that_are_not_deployed()
    {
        let game_root = test_root("ignore_missing_folder");
        let modloader = game_root.join("modloader");
        fs::create_dir_all(&modloader)
            .expect("the test fixture is created before this assertion reads it");
        let overrides = BTreeMap::from([("Ghost Mod".to_string(), 0)]);
        let rendered = super::render_profile_modloader_ini(
        "",
        "default",
        super::ModloaderRender {
            entries: &[],
            folder_overrides: &overrides,
            ignore_files: &[],
            modloader_root: &modloader,
        },
    )
        .expect("render profile")
        .expect("the profile is rendered");
        // ModLoader 0.3.9 crashes when IgnoreMods names a folder that does not
        // exist, so an override for a never-materialized folder must be dropped.
        assert!(!rendered.contains("Ghost Mod"), "ini was:\n{rendered}");
        assert!(!rendered.contains("IgnoreMods"), "ini was:\n{rendered}");
        remove_directory_if_exists(&game_root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn no_modloader_mods_writes_no_profile_and_no_modprof()
    {
        let game_root = test_root("materialize_no_ml");
        let source = game_root.join("sources").join("cleo_only");
        let config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("cleo_only")
            .join("mod.json");
        fs::create_dir_all(source.join("payload")).expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("payload").join("script.cs"), "x").expect("the test fixture is created before this assertion reads it");

        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        // A CLEO-only mod targets CLEO/, never a modloader sandbox.
        write_test_mod_config(
            &config,
            "cleo_only",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "CLEO",
            },
        );
        write_profile_entries(
            &game_root,
            &[test_profile_entry("cleo_only", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );

        materialize_profile_for_run(&game_root, "default").expect("the test fixture is created before this assertion reads it");

        // No modloader mods -> no managed profile written, so nothing to activate.
        assert!(!game_root.join("modloader").join("modloader.ini").exists());
        assert_eq!(modloader_run_profile(&game_root, "default"), None);
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_failed_copy_rolls_back_the_files_already_copied()
    {
        let game_root = test_root("run_copy_failure_rollback");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("payload")).expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("payload").join("a.txt"), b"new-a").expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("payload").join("b.txt"), b"new-b").expect("the test fixture is created before this assertion reads it");
        let destination = game_root.join("modloader").join("m");
        fs::create_dir_all(&destination).expect("the test fixture is created before this assertion reads it");
        fs::write(destination.join("a.txt"), b"old-a").expect("the test fixture is created before this assertion reads it");
        fs::write(destination.join("b.txt"), b"old-b").expect("the test fixture is created before this assertion reads it");
        let locked = destination.join("b.txt");
        let mut permissions = fs::metadata(&locked)
            .expect("the test fixture is created before this assertion reads it")
            .permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&locked, permissions).expect("the test fixture is created before this assertion reads it");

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

        let error = materialize_profile_for_run(&game_root, "default")
            .expect_err("writing over a read-only destination fails the run")
            .to_string();
        assert!(
            !error.contains("preflight"),
            "the run reached the copy stage: {error}"
        );
        let journals = game_root.join(".sa-mod-manager").join("journals");
        let attempted = fs::read_dir(&journals)
            .expect("the test fixture is created before this assertion reads it")
            .flatten()
            .filter_map(|entry| fs::read_to_string(entry.path()).ok())
            .any(|text| text.contains("a.txt"));
        assert!(attempted, "the journal records the attempted copy");

        assert_eq!(
            fs::read(destination.join("a.txt")).expect("the test fixture is created before this assertion reads it"),
            b"old-a",
            "an earlier copied file is restored by the rollback"
        );
        assert_eq!(
            fs::read(destination.join("b.txt")).expect("the test fixture is created before this assertion reads it"),
            b"old-b",
            "the read-only original is untouched"
        );
        for entry in fs::read_dir(&destination).expect("the test fixture is created before this assertion reads it").flatten()
        {
            let name = entry.file_name().to_string_lossy().to_string();
            assert!(!name.ends_with(".sa-tmp"), "staged copy left behind: {name}");
        }

        // remove_dir_all clears the read-only attribute on Windows itself.
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_run_copies_install_roots_in_their_configured_order()
    {
        // The planner orders an overlay (a chosen variant beside the full tree)
        // after the tree it overlays, and mod.json keeps that order. A run
        // must copy roots in that order rather than re-sort them by source
        // name: `Alt` sorts before `Base`, so a name sort makes the base win.
        let game_root = test_root("run_root_order");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("Base")).expect("create fixture");
        fs::create_dir_all(source.join("Alt")).expect("create fixture");
        fs::write(source.join("Base").join("a.txd"), b"base").expect("write fixture");
        fs::write(source.join("Base").join("b.txd"), b"base").expect("write fixture");
        fs::write(source.join("Alt").join("a.txd"), b"alt").expect("write fixture");
        let config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("m")
            .join("mod.json");
        fs::create_dir_all(config.parent().expect("config has a parent")).expect("create fixture");
        let text = serde_json::json!({
            "version": 1,
            "id": "m",
            "package": source.display().to_string(),
            "source_root": source.display().to_string(),
            "enabled": true,
            "install_roots": [
                {"source": "Base", "target": "modloader/m", "kind": "modloader", "enabled": true},
                {"source": "Alt", "target": "modloader/m", "kind": "modloader", "enabled": true}
            ]
        });
        fs::write(&config, text.to_string()).expect("write fixture");
        write_profile_entries(
            &game_root,
            &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );

        materialize_profile_for_run(&game_root, "default").expect("materialize the profile");

        let deployed = game_root.join("modloader").join("m");
        assert_eq!(
            fs::read(deployed.join("a.txd")).expect("read overlaid file"),
            b"alt",
            "the later root (the overlay) wins the shared file"
        );
        assert_eq!(fs::read(deployed.join("b.txd")).expect("read base file"), b"base");
        remove_directory_if_exists(&game_root).expect("remove fixture");
    }

    /// One mod whose payload root is `payload`, deployed to `modloader/m`.
    fn single_payload_mod(game_root: &Path, files: &[(&str, &[u8])]) -> PathBuf
    {
        let source = game_root.join("sources").join("m");
        for (relative, bytes) in files
        {
            let path = source.join("payload").join(relative);
            fs::create_dir_all(path.parent().expect("parent")).expect("create fixture");
            fs::write(&path, bytes).expect("write fixture");
        }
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
            game_root,
            &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );
        return config;
    }

    #[test]
    fn a_winner_rule_never_drops_a_file_its_winner_does_not_provide()
    {
        // `modloader/shared/*.dat -> b` decides which copy of a .dat both
        // mods provide. It suppressed every other mod's copy of any matching
        // file, so `only_a.dat`, which `b` does not have, was installed by
        // nobody.
        let game_root = test_root("run_winner_scope");
        let mut entries = Vec::new();
        for (id, load_order, files) in [
            ("a", FIRST_LOAD_ORDER, vec![("x.dat", "from a"), ("only_a.dat", "only a")]),
            ("b", SECOND_LOAD_ORDER, vec![("x.dat", "from b")]),
        ]
        {
            let source = game_root.join("sources").join(id);
            for (name, text) in files
            {
                fs::create_dir_all(source.join("payload")).expect("create fixture");
                fs::write(source.join("payload").join(name), text).expect("write fixture");
            }
            let config = game_root
                .join(".sa-mod-manager")
                .join("mods")
                .join(id)
                .join("mod.json");
            write_test_mod_config(
                &config,
                id,
                &source,
                TestModConfigRoot {
                    source: "payload",
                    target: "modloader/shared",
                },
            );
            let test_profile_entry_value_2 = test_profile_entry(id, TestModState::Enabled, load_order, &config);
            entries.push(test_profile_entry_value_2);
        }
        // b loads last, so load order alone would also pick b for x.dat; put
        // a last to show the rule, not the order, decides the shared file.
        entries[0].load_order = THIRD_LOAD_ORDER;
        let mut extra = BTreeMap::new();
        extra.insert(
            "winners".to_string(),
            serde_json::json!({"modloader/shared/*.dat": "b"}),
        );
        let profile = ProfileJson {
            name: "default".to_string(),
            mods: entries,
            extra,
            ..Default::default()
        };
        write_profile_json_file(
            &game_root.join(".sa-mod-manager").join("profiles").join("default.json"),
            &game_root,
            &profile,
        )
        .expect("write profile");

        materialize_profile_for_run(&game_root, "default").expect("run");

        let shared = game_root.join("modloader").join("shared");
        assert_eq!(fs::read_to_string(shared.join("x.dat")).expect("read"), "from b");
        assert_eq!(
            fs::read_to_string(shared.join("only_a.dat")).expect("a's file its winner lacks is installed"),
            "only a"
        );
        remove_directory_if_exists(&game_root).expect("remove fixture");
    }

    #[test]
    fn a_winner_rule_naming_a_mod_the_run_leaves_out_decides_nothing()
    {
        // The run only knew the files of the mods it deploys, and a claimed
        // winner it did not know counted as providing everything: with `b`
        // disabled or removed, `a`'s copy of x.dat was suppressed and nobody
        // installed it, while preflight said load order would decide.
        for (label, b_state) in [("disabled", Some(TestModState::Disabled)), ("removed", None)]
        {
            let game_root = test_root(&format!("run_winner_left_out_{label}"));
            let mut entries = Vec::new();
            for (id, load_order, state) in [
                ("a", FIRST_LOAD_ORDER, Some(TestModState::Enabled)),
                ("b", SECOND_LOAD_ORDER, b_state),
            ]
            {
                let source = game_root.join("sources").join(id);
                fs::create_dir_all(source.join("payload")).expect("create fixture");
                fs::write(source.join("payload").join("x.dat"), format!("from {id}"))
                    .expect("write fixture");
                let config = game_root
                    .join(".sa-mod-manager")
                    .join("mods")
                    .join(id)
                    .join("mod.json");
                write_test_mod_config(
                    &config,
                    id,
                    &source,
                    TestModConfigRoot {
                        source: "payload",
                        target: "modloader/shared",
                    },
                );
                if let Some(state) = state
                {
                    let test_profile_entry_value = test_profile_entry(id, state, load_order, &config);
                    entries.push(test_profile_entry_value);
                }
            }
            let mut extra = BTreeMap::new();
            extra.insert(
                "winners".to_string(),
                serde_json::json!({"modloader/shared/*.dat": "b"}),
            );
            let profile = ProfileJson {
                name: "default".to_string(),
                mods: entries,
                extra,
                ..Default::default()
            };
            write_profile_json_file(
                &game_root.join(".sa-mod-manager").join("profiles").join("default.json"),
                &game_root,
                &profile,
            )
            .expect("write profile");

            materialize_profile_for_run(&game_root, "default").expect("run");

            assert_eq!(
                fs::read_to_string(game_root.join("modloader").join("shared").join("x.dat"))
                    .unwrap_or_else(|_| panic!("x.dat is installed with b {label}")),
                "from a"
            );
            remove_directory_if_exists(&game_root).expect("remove fixture");
        }
    }

    #[test]
    fn a_winner_whose_files_are_only_known_once_extracted_still_wins()
    {
        // `b` has no library copy: its package is an archive the run extracts
        // as it copies, so its files cannot be listed beforehand. The rule
        // naming it must still decide the file it provides; treating an
        // unlisted winner as providing nothing let `a` (later in load order)
        // overwrite b's copy.
        use std::io::Write;
        let game_root = test_root("run_winner_archive_package");
        let a_source = game_root.join("sources").join("a");
        fs::create_dir_all(a_source.join("payload")).expect("create fixture");
        fs::write(a_source.join("payload").join("x.dat"), "from a").expect("write fixture");
        let a_config = game_root.join(".sa-mod-manager").join("mods").join("a").join("mod.json");
        write_test_mod_config(
            &a_config,
            "a",
            &a_source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/shared",
            },
        );
        let archive = game_root.join("downloads").join("b.zip");
        fs::create_dir_all(archive.parent().expect("downloads")).expect("create fixture");
        let mut zip = zip::ZipWriter::new(fs::File::create(&archive).expect("create archive"));
        zip.start_file("payload/x.dat", zip::write::SimpleFileOptions::default())
            .expect("start entry");
        zip.write_all(b"from b").expect("write entry");
        zip.finish().expect("finish archive");
        let b_config = game_root.join(".sa-mod-manager").join("mods").join("b").join("mod.json");
        fs::create_dir_all(b_config.parent().expect("config dir")).expect("create fixture");
        fs::write(
            &b_config,
            serde_json::json!({
                "version": 1,
                "id": "b",
                "package": archive,
                "enabled": true,
                "install_roots": [{"source": "payload", "target": "modloader/shared", "kind": "modloader", "enabled": true}]
            })
            .to_string(),
        )
        .expect("write fixture");
        let mut extra = BTreeMap::new();
        extra.insert("winners".to_string(), serde_json::json!({"modloader/shared/*.dat": "b"}));
        let profile = ProfileJson {
            name: "default".to_string(),
            mods: vec![
                test_profile_entry("b", TestModState::Enabled, FIRST_LOAD_ORDER, &b_config),
                test_profile_entry("a", TestModState::Enabled, SECOND_LOAD_ORDER, &a_config),
            ],
            extra,
            ..Default::default()
        };
        write_profile_json_file(
            &game_root.join(".sa-mod-manager").join("profiles").join("default.json"),
            &game_root,
            &profile,
        )
        .expect("write profile");

        materialize_profile_for_run(&game_root, "default").expect("run");

        assert_eq!(
            fs::read_to_string(game_root.join("modloader").join("shared").join("x.dat"))
                .expect("x.dat is installed"),
            "from b"
        );
        remove_directory_if_exists(&game_root).expect("remove fixture");
    }

    #[test]
    fn a_failure_after_the_mods_are_copied_rolls_the_run_back()
    {
        // Steps after the copies (journaling preflight overrides, the final
        // journal sync, reading launch settings) returned their error as is:
        // the game folder stayed modded and nothing said which journal undoes
        // it. Any failure once copying has begun must roll the run back.
        let game_root = test_root("run_fail_after_copy");
        single_payload_mod(&game_root, &[("a.txt", b"modded")]);
        let deployed = game_root.join("modloader").join("m").join("a.txt");
        fs::create_dir_all(deployed.parent().expect("parent")).expect("create fixture");
        fs::write(&deployed, b"original").expect("write fixture");

        super::FAIL_AFTER_COPY.with(|flag| flag.set(true));
        let result = materialize_profile_for_run(&game_root, "default");
        super::FAIL_AFTER_COPY.with(|flag| flag.set(false));

        assert!(result.is_err(), "the injected failure is reported");
        assert_eq!(
            fs::read(&deployed).expect("read"),
            b"original",
            "the game folder is restored"
        );
        remove_directory_if_exists(&game_root).expect("remove fixture");
    }

    #[test]
    fn a_run_refuses_while_an_interrupted_install_awaits_recovery()
    {
        // A crashed permanent install leaves install.lock and a half-applied
        // game folder. A run over it would back up half-installed files as
        // originals, and recovering the install would then conflict with it.
        let game_root = test_root("run_over_interrupted_install");
        single_payload_mod(&game_root, &[("a.txt", b"a")]);
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx-dead.journal");
        fs::create_dir_all(journal.parent().expect("parent")).expect("create fixture");
        fs::write(&journal, "version=1\n").expect("write fixture");
        fs::write(
            game_root.join(".sa-mod-manager").join("install.lock"),
            format!(
                "version=1\ntxid=tx-dead\njournal={}\npid={}\n",
                escape_value(&journal.display().to_string()),
                u32::MAX
            ),
        )
        .expect("write the interrupted install's lock");

        let error = materialize_profile_for_run(&game_root, "default")
            .expect_err("a run waits for the interrupted install to be recovered")
            .to_string();
        assert!(error.contains("recover"), "the refusal names the way out: {error}");
        assert!(!game_root.join("modloader").join("m").exists(), "nothing was materialized");
        remove_directory_if_exists(&game_root).expect("remove fixture");
    }

    #[test]
    fn cleanup_keeps_a_folder_that_existed_before_the_run()
    {
        // Rollback removed every empty parent of a removed file up to the game
        // root, so a folder that was there (empty) before the run was deleted.
        let game_root = test_root("run_keeps_prior_dir");
        single_payload_mod(&game_root, &[("sub/a.txt", b"a")]);
        let prior = game_root.join("modloader").join("m").join("sub");
        fs::create_dir_all(&prior).expect("create the folder the game already had");

        let journal = materialize_profile_for_run(&game_root, "default").expect("run");
        assert!(prior.join("a.txt").is_file());
        crate::planning::rollback_journal(&journal, &game_root).expect("clean up");

        assert!(!prior.join("a.txt").exists(), "the run's file is removed");
        assert!(prior.is_dir(), "a folder that existed before the run is kept");
        remove_directory_if_exists(&game_root).expect("remove fixture");
    }

    #[test]
    fn cleanup_removes_a_folder_the_run_created_even_for_a_blocked_file()
    {
        // The copy creates every destination folder up front; a file then
        // blocked (save data is never deployed) left its new folder behind,
        // because rollback only removed folders above files it removed.
        let game_root = test_root("run_removes_created_dir");
        single_payload_mod(&game_root, &[("a.txt", b"a"), ("newdir/GTASAsf1.b", b"save")]);

        let journal = materialize_profile_for_run(&game_root, "default").expect("run");
        assert!(!game_root.join("modloader").join("m").join("newdir").join("GTASAsf1.b").exists());
        crate::planning::rollback_journal(&journal, &game_root).expect("clean up");

        assert!(
            !game_root.join("modloader").join("m").join("newdir").exists(),
            "a folder the run created is removed"
        );
        assert!(!game_root.join("modloader").exists(), "so is every folder above it the run created");
        remove_directory_if_exists(&game_root).expect("remove fixture");
    }

    #[test]
    fn a_run_repeated_within_one_second_still_restores_the_original()
    {
        // prepare -> cleanup -> prepare can happen within one second from a
        // script or a host. The second run must journal its own backup of
        // the original rather than inherit the first run's transaction.
        let game_root = test_root("run_same_second");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("payload")).expect("create fixture");
        fs::write(source.join("payload").join("a.txt"), b"modded").expect("write fixture");
        let destination = game_root.join("modloader").join("m");
        fs::create_dir_all(&destination).expect("create fixture");
        fs::write(destination.join("a.txt"), b"original").expect("write fixture");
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

        let first = materialize_profile_for_run(&game_root, "default").expect("first run");
        crate::planning::rollback_journal(&first, &game_root).expect("clean up the first run");
        let second = materialize_profile_for_run(&game_root, "default").expect("second run");
        assert_ne!(first, second, "each run has its own journal");
        assert_eq!(fs::read(destination.join("a.txt")).expect("read"), b"modded");
        crate::planning::rollback_journal(&second, &game_root).expect("clean up the second run");
        assert_eq!(
            fs::read(destination.join("a.txt")).expect("read restored"),
            b"original",
            "cleanup of the second run restores the original"
        );
        remove_directory_if_exists(&game_root).expect("remove fixture");
    }

    struct TestModConfigRoot<'a>
    {
        source: &'a str,
        target: &'a str,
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

    fn write_test_mod_config(
        path: &Path,
        id: &str,
        source_root: &Path,
        root: TestModConfigRoot<'_>,
    )
    {
        if let Some(parent) = path.parent()
        {
            fs::create_dir_all(parent).expect("the test fixture is created before this assertion reads it");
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
        fs::write(path, text).expect("the test fixture is created before this assertion reads it");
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
        write_profile_json_file(&profile_path, game_root, &profile).expect("the test fixture is created before this assertion reads it");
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
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&root).expect("the test fixture is created before this assertion reads it");
        // Materialization now requires a real-looking GTA install; give the
        // temp root the executable ensure_gta_install checks for.
        fs::write(root.join("gta_sa.exe"), b"").expect("the test fixture is created before this assertion reads it");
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
