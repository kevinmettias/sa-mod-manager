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
            .fixture("constraints are satisfiable");
        let position = |needle: &str| {
            order
                .iter()
                .map(String::as_str)
                .position(|folder| folder.eq_ignore_ascii_case(needle))
                .fixture("folder is present")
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
            super::solve_folder_order_with(&mods, &[]).fixture("no constraints"),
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
        fs::create_dir_all(early_source.join("payload")).fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(late_source.join("payload")).fixture("the test fixture is created before this assertion reads it");
        fs::write(early_source.join("payload").join("left.dff"), "e").fixture("the test fixture is created before this assertion reads it");
        fs::write(late_source.join("payload").join("right.dff"), "l").fixture("the test fixture is created before this assertion reads it");

        ensure_state(&game_root).fixture("the test fixture is created before this assertion reads it");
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

        let journal = materialize_profile_for_run(&game_root, "default").fixture("the test fixture is created before this assertion reads it");

        let ini = fs::read_to_string(game_root.join("modloader").join("modloader.ini")).fixture("the test fixture is created before this assertion reads it");
        // Later load order -> higher ModLoader priority (wins at runtime, where
        // the run's -modprof profile applies, not the untouched active one).
        let priorities = crate::planning::read_modloader_priorities_for_profile(&game_root, "default").fixture("the test fixture is created before this assertion reads it");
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
        let journal_text = fs::read_to_string(&journal).fixture("the test fixture is created before this assertion reads it");
        assert!(
            journal_text.contains("modloader.ini"),
            "ini write should be journaled for rollback"
        );
        remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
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
            .fixture("the test fixture is created before this assertion reads it");
        fs::write(source.join("payload").join("one.dff"), "1")
            .fixture("the test fixture is created before this assertion reads it");
        ensure_state(&game_root).fixture("the test fixture is created before this assertion reads it");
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
        .fixture("the test fixture is created before this assertion reads it");

        let ini = fs::read_to_string(game_root.join("modloader").join("modloader.ini"))
            .fixture("the test fixture is created before this assertion reads it");
        assert!(ini.contains("[Folder.Config]"), "ini was:\n{ini}");
        assert!(ini.contains("Profile = SAMM_default"), "ini was:\n{ini}");
        assert!(ini.contains("Parents = Default"), "ini was:\n{ini}");
        assert!(!ini.contains("Parents = SAMM_default"), "self-parent must be avoided");
        remove_directory_if_exists(&game_root)
            .fixture("the test fixture is created before this assertion reads it");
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
        fs::create_dir_all(on_source.join("payload")).fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(off_source.join("payload")).fixture("the test fixture is created before this assertion reads it");
        fs::write(on_source.join("payload").join("left.dff"), "on").fixture("the test fixture is created before this assertion reads it");
        fs::write(off_source.join("payload").join("right.dff"), "off").fixture("the test fixture is created before this assertion reads it");

        ensure_state(&game_root).fixture("the test fixture is created before this assertion reads it");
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
            .fixture("the test fixture is created before this assertion reads it");

        materialize_profile_for_run(&game_root, "default").fixture("the test fixture is created before this assertion reads it");

        let ini = fs::read_to_string(game_root.join("modloader").join("modloader.ini")).fixture("the test fixture is created before this assertion reads it");
        assert!(
            ini.contains("[Profiles.SAMM_default.IgnoreMods]"),
            "ini was:\n{ini}"
        );
        assert!(
            ini.contains("off_mod"),
            "disabled folder should be ignored; ini was:\n{ini}"
        );
        assert!(
            !ini.lines().any(|line| line.trim_start().starts_with("off_mod =")),
            "a disabled profile entry must not contribute a priority; ini was:\n{ini}"
        );
        // The disabled folder was pre-existing (a persistent install); the run
        // ignores it rather than treating it as materialized output.
        assert!(game_root.join("modloader").join("off_mod").exists());
        remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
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
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(source.join("payload").join("left.dff"), "on").fixture("write fixture");
        ensure_state(&game_root).fixture("create state");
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
        fs::create_dir_all(game_root.join("modloader").join("Carros \u{c7}")).fixture("create fixture");
        let ini_path = game_root.join("modloader").join("modloader.ini");
        fs::write(
            &ini_path,
            b"[Folder.Config]\r\nProfile = Mine\r\n\r\n[Profiles.Mine.IgnoreMods]\r\nCarros \xC7\r\n",
        )
        .fixture("write a cp1252 ini");

        materialize_profile_for_run(&game_root, "default").fixture("run");

        let bytes = fs::read(&ini_path).fixture("read ini");
        let contains = |needle: &[u8]| bytes.windows(needle.len()).any(|window| window == needle);
        assert!(contains(b"Profile = Mine\r\n"), "keeps its CRLF lines: {}", String::from_utf8_lossy(&bytes));
        assert!(!bytes.windows(PAIR_WINDOW).any(|pair| pair[1] == b'\n' && pair[0] != b'\r'), "no bare LF");
        assert!(contains(b"[Profiles.Mine.IgnoreMods]"), "{}", String::from_utf8_lossy(&bytes));
        assert!(contains(b"Carros \xC7"), "the name keeps its code page bytes");
        assert!(contains(b"[Profiles.SAMM_default.Priority]"), "{}", String::from_utf8_lossy(&bytes));
        remove_directory_if_exists(&game_root).fixture("remove fixture");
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
        fs::create_dir_all(off_source.join("payload")).fixture("create fixture");
        fs::write(off_source.join("payload").join("right.dff"), "off").fixture("write fixture");
        ensure_state(&game_root).fixture("create state");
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
        fs::create_dir_all(game_root.join("modloader").join("off_mod")).fixture("create fixture");

        materialize_profile_for_run(&game_root, "default").fixture("run");

        let ini = fs::read_to_string(game_root.join("modloader").join("modloader.ini"))
            .fixture("the run writes the managed section");
        assert!(ini.contains("[Profiles.SAMM_default.IgnoreMods]"), "ini was:\n{ini}");
        assert!(ini.contains("off_mod"), "ini was:\n{ini}");
        assert_eq!(
            modloader_run_profile(&game_root, "default").as_deref(),
            Some("SAMM_default"),
            "the launch activates the section that ignores it"
        );
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn ignoremods_omits_folders_that_are_not_deployed()
    {
        let game_root = test_root("ignore_missing_folder");
        let modloader = game_root.join("modloader");
        fs::create_dir_all(&modloader)
            .fixture("the test fixture is created before this assertion reads it");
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
        .fixture("render profile")
        .fixture("the profile is rendered");
        // ModLoader 0.3.9 crashes when IgnoreMods names a folder that does not
        // exist, so an override for a never-materialized folder must be dropped.
        assert!(!rendered.contains("Ghost Mod"), "ini was:\n{rendered}");
        assert!(!rendered.contains("IgnoreMods"), "ini was:\n{rendered}");
        remove_directory_if_exists(&game_root)
            .fixture("the test fixture is created before this assertion reads it");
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
        fs::create_dir_all(source.join("payload")).fixture("the test fixture is created before this assertion reads it");
        fs::write(source.join("payload").join("script.cs"), "x").fixture("the test fixture is created before this assertion reads it");

        ensure_state(&game_root).fixture("the test fixture is created before this assertion reads it");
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

        materialize_profile_for_run(&game_root, "default").fixture("the test fixture is created before this assertion reads it");

        // No modloader mods -> no managed profile written, so nothing to activate.
        assert!(!game_root.join("modloader").join("modloader.ini").exists());
        assert_eq!(modloader_run_profile(&game_root, "default"), None);
        remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_run_does_not_inherit_a_managed_profile_left_active()
    {
        // `prepare-run pa --activate` then `cleanup-run --keep-ini` leaves
        // `SAMM_pa` active. The next run's managed profile took the active
        // profile as its parent, and ModLoader adds a parent's IgnoreMods to
        // its child's: a mod pa disabled was ignored in every later run.
        let game_root = test_root("managed_parent_left_active");
        let source = game_root.join("sources").join("roads");
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(source.join("payload").join("roads.txd"), "roads").fixture("write fixture");
        ensure_state(&game_root).fixture("create state");
        let config = game_root.join(".sa-mod-manager").join("mods").join("roads").join("mod.json");
        write_test_mod_config(
            &config,
            "roads",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/roads",
            },
        );
        write_profile_entries(
            &game_root,
            &[test_profile_entry("roads", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );
        fs::create_dir_all(game_root.join("modloader")).fixture("create modloader");
        fs::write(
            game_root.join("modloader").join("modloader.ini"),
            "[Profiles.SAMM_pa.Config]\nParents = Default\n\n[Profiles.SAMM_pa.IgnoreMods]\nroads\n\n[Folder.Config]\nProfile = SAMM_pa\n",
        )
        .fixture("write ini");

        materialize_profile_for_run(&game_root, "default").fixture("run");

        let ini = fs::read_to_string(game_root.join("modloader").join("modloader.ini"))
            .fixture("the run writes the managed section");
        assert!(ini.contains("[Profiles.SAMM_default.Config]\nParents = Default"), "ini was:\n{ini}");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }
