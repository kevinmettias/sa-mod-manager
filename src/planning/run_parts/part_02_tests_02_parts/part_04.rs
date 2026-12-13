/// More ModLoader folders than ModLoader's default `PriorityLimit` of 100.
const OVERFLOW_FOLDER_COUNT: usize = 120;

    #[test]
    fn cleaning_up_a_run_again_leaves_a_later_run_alone()
    {
        // `cleanup-run` takes a journal path, and every prepare prints a new
        // one, so re-running an earlier cleanup (shell history) names a run
        // that is already rolled back. Its records still matched the files a
        // later run of the same mod deployed, so it rolled that run back and
        // restored its own stale originals over a file the game had updated
        // in between. A journal rolls back once.
        let game_root = test_root("run_cleanup_again");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(source.join("payload").join("shared.txt"), b"modded").fixture("write fixture");
        fs::write(source.join("payload").join("added.txt"), b"added").fixture("write fixture");
        fs::write(game_root.join("shared.txt"), b"original").fixture("write fixture");
        ensure_state(&game_root).fixture("create state");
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
                target: ".",
            },
        );
        write_profile_entries(
            &game_root,
            &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );
        let first = materialize_profile_for_run(&game_root, "default").fixture("first run");
        crate::planning::rollback_journal(&first, &game_root).fixture("clean up the first run");
        // A game update changes the original between the two runs.
        fs::write(game_root.join("shared.txt"), b"updated").fixture("update the original");
        let second = materialize_profile_for_run(&game_root, "default").fixture("second run");

        crate::planning::rollback_journal(&first, &game_root)
            .fixture("cleaning up a finished run again is not an error");

        assert_eq!(
            fs::read(game_root.join("shared.txt")).fixture("read shared"),
            b"modded",
            "the later run's file stays deployed"
        );
        assert!(game_root.join("added.txt").exists(), "and so does the file it added");
        crate::planning::rollback_journal(&second, &game_root).fixture("clean up the second run");
        assert_eq!(
            fs::read(game_root.join("shared.txt")).fixture("read shared"),
            b"updated",
            "the original the game updated comes back, not the older one"
        );
        assert!(!game_root.join("added.txt").exists());
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn a_skip_pattern_with_a_folder_holds_back_the_file_whatever_the_root()
    {
        // `profile-skip <profile> data/handling.cfg` was matched against the
        // file's path below its root's source. A root whose source is the
        // folder itself (here `payload` -> `data`) places the file as
        // `handling.cfg` below it, so the pattern never matched and the run
        // copied the file the user had asked it to hold back.
        let game_root = test_root("run_skip_folder_pattern");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(source.join("payload").join("handling.cfg"), b"modded").fixture("write fixture");
        fs::write(source.join("payload").join("timecyc.dat"), b"modded").fixture("write fixture");
        fs::create_dir_all(game_root.join("data")).fixture("create fixture");
        fs::write(game_root.join("data").join("handling.cfg"), b"original").fixture("write fixture");
        ensure_state(&game_root).fixture("create state");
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
                target: "data",
            },
        );
        write_profile_entries(
            &game_root,
            &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );
        crate::workspace::set_profile_skip_file(
            &game_root,
            "default",
            "data/handling.cfg",
            ProfileModActivation::Enabled,
        )
        .fixture("skip the file");

        let journal = materialize_profile_for_run(&game_root, "default").fixture("run");

        assert_eq!(
            fs::read(game_root.join("data").join("handling.cfg")).fixture("read"),
            b"original",
            "the skipped file is not copied"
        );
        assert_eq!(
            fs::read(game_root.join("data").join("timecyc.dat")).fixture("read"),
            b"modded",
            "the rest of the root still is"
        );
        crate::planning::rollback_journal(&journal, &game_root).fixture("clean up");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[cfg(windows)]
    #[test]
    fn cleaning_up_the_earlier_of_two_stacked_runs_names_the_run_to_clean_first()
    {
        // A run prepared over another replaces the earlier run's files, and
        // the earlier run's cleanup then refuses with a bare "changed after
        // this transaction", which does not say that cleaning up the later
        // run first is all it takes.
        let game_root = test_root("stacked_cleanup_order");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(source.join("payload").join("m.txt"), b"one").fixture("version one");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write exe");
        ensure_state(&game_root).fixture("create state");
        let config = game_root.join(".sa-mod-manager").join("mods").join("m").join("mod.json");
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
        let earlier = prepare_run(&game_root, "default", PrepareRunOptions::default()).fixture("the earlier run");
        fs::write(source.join("payload").join("m.txt"), b"two").fixture("version two");
        let later = prepare_run(&game_root, "default", PrepareRunOptions::default()).fixture("the later run");

        let refused = rollback_journal(Path::new(&earlier.journal), &game_root)
            .expect_err("the earlier run's file was replaced")
            .to_string();

        let later_txid = Path::new(&later.journal)
            .file_stem()
            .and_then(OsStr::to_str)
            .fixture("the later run's id")
            .to_string();
        assert!(refused.contains(&later_txid), "the message names the run to clean up first: {refused}");
        rollback_journal(Path::new(&later.journal), &game_root).fixture("clean up the later run");
        rollback_journal(Path::new(&earlier.journal), &game_root).fixture("then the earlier one");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn the_earlier_of_two_stacked_runs_waits_even_when_the_later_one_wrote_nothing()
    {
        // A run prepared over another skips every file the earlier one already
        // deployed identically, so its journal holds no record of them, and
        // the earlier run's cleanup found nothing changed: it took those files
        // out from under the later run, which was still recorded as applied
        // over a vanilla folder.
        let game_root = test_root("stacked_identical_cleanup_order");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(source.join("payload").join("m.txt"), b"one").fixture("write payload");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write exe");
        ensure_state(&game_root).fixture("create state");
        let config = game_root.join(".sa-mod-manager").join("mods").join("m").join("mod.json");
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
        let earlier = prepare_run(&game_root, "default", PrepareRunOptions::default()).fixture("the earlier run");
        let later = prepare_run(&game_root, "default", PrepareRunOptions::default()).fixture("the later run");
        let deployed = game_root.join("modloader").join("m").join("m.txt");

        let refused = rollback_journal(Path::new(&earlier.journal), &game_root)
            .expect_err("a later run still counts on the earlier run's files")
            .to_string();

        let later_txid = Path::new(&later.journal)
            .file_stem()
            .and_then(OsStr::to_str)
            .fixture("the later run's id")
            .to_string();
        assert!(refused.contains(&later_txid), "the message names the run to clean up first: {refused}");
        assert!(deployed.is_file(), "the later run keeps its files");
        rollback_journal(Path::new(&later.journal), &game_root).fixture("clean up the later run");
        rollback_journal(Path::new(&earlier.journal), &game_root).fixture("then the earlier one");
        assert!(!deployed.exists(), "both runs are cleaned up");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn a_profile_patch_never_edits_the_managers_own_state()
    {
        // A profile's patches name a target path and apply on every run, and
        // a shared profile bundle carries them. A target inside the manager's
        // `.sa-mod-manager` folder rewrote its own records: the active
        // profile here, or a mod config's source folder or install targets.
        let game_root = test_root("patch_manager_state");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(source.join("payload").join("m.txt"), b"m").fixture("write fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write exe");
        ensure_state(&game_root).fixture("create state");
        let config = game_root.join(".sa-mod-manager").join("mods").join("m").join("mod.json");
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
        let marker = game_root.join(".sa-mod-manager").join("active-profile");
        fs::write(&marker, "default\n").fixture("select the profile");
        let mut profile = crate::workspace::load_profile_for_edit(&game_root, "default").fixture("profile");
        profile.extra.insert(
            "patches".to_string(),
            serde_json::json!({
                ".SA-Mod-Manager/active-profile": [{"op": "replace-line", "match": "default", "line": "evil"}]
            }),
        );
        crate::workspace::write_profile_json(&game_root, &profile).fixture("save the patch");

        let report = prepare_run(&game_root, "default", PrepareRunOptions::default()).fixture("run");

        assert_eq!(fs::read_to_string(&marker).fixture("read the marker"), "default\n", "the manager's state is untouched");
        let journal = fs::read_to_string(&report.journal).fixture("read the journal");
        assert!(journal.contains("blocked_state="), "the refused patch is recorded: {journal}");
        rollback_journal(Path::new(&report.journal), &game_root).fixture("clean up");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn a_launch_that_hands_the_game_off_is_cleaned_up_after_the_game()
    {
        // Steam and the Rockstar launcher restart a game started directly,
        // and a launcher starts the game and exits: the process a launch
        // started is not the game. The run was rolled back as soon as that
        // process exited, under the game still starting. Here the game (a
        // copy of cmd waiting about three seconds on ping) is already running
        // from the game folder when the launched process exits at once.
        let game_root = test_root("launch_handoff");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(source.join("payload").join("m.txt"), b"m").fixture("write fixture");
        let shell = env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string());
        fs::copy(&shell, game_root.join("gta_sa.exe")).fixture("the stand-in game");
        ensure_state(&game_root).fixture("create state");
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
        crate::workspace::set_profile_launch_executable(&game_root, "default", Some(shell))
            .fixture("set launcher");
        crate::workspace::set_profile_launch_args(
            &game_root,
            "default",
            vec!["/C".to_string(), "exit".to_string(), "0".to_string()],
        )
        .fixture("set launch args");
        let started = Instant::now();
        let mut game = Command::new(game_root.join("gta_sa.exe"))
            .args(["/C", "ping", "-n", "4", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .fixture("the game the launcher handed off to");

        prepare_run(
            &game_root,
            "default",
            PrepareRunOptions {
                launch: true,
                ..Default::default()
            },
        )
        .fixture("launch");

        assert!(
            // literal: allow: the fixture value is the specimen under judgment
            started.elapsed() >= Duration::from_secs(2),
            "the run was cleaned up {:?} after the launch, before the game closed",
            started.elapsed()
        );
        assert!(!game_root.join("modloader").join("m").join("m.txt").exists(), "and it was cleaned up");
        game.wait().fixture("the game has closed");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn more_modloader_folders_than_the_priority_limit_keep_their_order()
    {
        // ModLoader clamps every priority to `[Folder.Config] PriorityLimit`
        // (100 unless set) and breaks ties by folder name. Spreading 120
        // folders over 100 values tied neighbours, so the folder name, not
        // the profile's load order, decided which of them won.
        let game_root = test_root("priority_limit_overflow");
        let modloader = game_root.join("modloader");
        fs::create_dir_all(&modloader).fixture("create fixture");
        let mut entries = Vec::new();
        for index in 0..OVERFLOW_FOLDER_COUNT
        {
            // Names run against load order, so a name tie-break reverses it.
            let id = format!("m{:03}", OVERFLOW_FOLDER_COUNT - index);
            let config = game_root.join(".sa-mod-manager").join("mods").join(&id).join("mod.json");
            let target = format!("modloader/{id}");
            write_test_mod_config(
                &config,
                &id,
                &game_root.join("sources").join(&id),
                TestModConfigRoot {
                    source: "payload",
                    target: &target,
                },
            );
            let load_order = i32::try_from(index).fixture("a small load order");
            let entry = test_profile_entry(&id, TestModState::Enabled, load_order, &config);
            entries.push(entry);
        }
        let rendered = super::render_profile_modloader_ini(
            "",
            "default",
            super::ModloaderRender {
                entries: &entries,
                folder_overrides: &BTreeMap::new(),
                ignore_files: &[],
                modloader_root: &modloader,
            },
        )
        .fixture("render profile")
        .fixture("the profile is rendered");
        let limit = crate::planning::run::modloader_priority_limit(&rendered);
        let priorities = crate::planning::parse_modloader_priorities_for(&rendered, "SAMM_default");
        let in_load_order: Vec<i32> = entries
            .iter()
            .map(|entry| priorities.by_folder.get(&entry.id).copied().unwrap_or_default())
            .collect();
        assert!(
            in_load_order.windows(PAIR_WINDOW).all(|pair| pair[0] < pair[1]),
            "every later folder outranks the one before it: {in_load_order:?}"
        );
        assert!(
            in_load_order.iter().all(|priority| *priority <= limit),
            "ModLoader keeps each priority only up to the ini's limit {limit}: {in_load_order:?}"
        );
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn a_held_modloader_folder_already_in_place_is_ignored_not_ranked()
    {
        // A run skips a mod held for review ("requires review before it can
        // run"), but its ModLoader settings still ranked the mod's folder and
        // never ignored it. A folder already in modloader/ (an adopted mod's)
        // then loaded, at the top priority, the moment the game started.
        let game_root = test_root("held_folder_in_place");
        let held_source = game_root.join("sources").join("held");
        fs::create_dir_all(held_source.join("payload")).fixture("create fixture");
        fs::write(held_source.join("payload").join("roads.txd"), "held").fixture("write fixture");
        ensure_state(&game_root).fixture("create state");
        let held_config = game_root.join(".sa-mod-manager").join("mods").join("held").join("mod.json");
        write_test_mod_config(
            &held_config,
            "held",
            &held_source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/held_mod",
            },
        );
        let mut config: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&held_config).fixture("read config")).fixture("parse config");
        config["review"] = serde_json::Value::String("needs-review".to_string());
        fs::write(&held_config, config.to_string()).fixture("hold the mod for review");
        write_profile_entries(
            &game_root,
            &[test_profile_entry("held", TestModState::Enabled, FIRST_LOAD_ORDER, &held_config)],
        );
        fs::create_dir_all(game_root.join("modloader").join("held_mod")).fixture("the folder is in place");

        // `--force` is how a run goes ahead past the review hold.
        materialize_profile_for_run_preflighted_with_force(
            &game_root,
            "default",
            Activation::LeaveInactive,
            ForceMode::Forced,
        )
        .fixture("run");

        let ini = fs::read_to_string(game_root.join("modloader").join("modloader.ini"))
            .fixture("the run writes the managed section");
        let priorities = crate::planning::parse_modloader_priorities_for(&ini, "SAMM_default");
        assert!(!priorities.by_folder.contains_key("held_mod"), "a held mod is not ranked:\n{ini}");
        assert!(ini.contains("[Profiles.SAMM_default.IgnoreMods]"), "ini was:\n{ini}");
        assert!(ini.contains("held_mod"), "ModLoader skips the held folder:\n{ini}");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn a_folder_priority_pinned_above_the_limit_outranks_the_others()
    {
        // `profile-priority p cara 150` pins a folder above ModLoader's
        // default PriorityLimit (100) so it wins. The pin was clamped to the
        // limit, where the last folder of the load order already sat: the two
        // tied, and ModLoader's folder-name tie-break, not the pin, decided.
        let game_root = test_root("pinned_above_limit");
        let modloader = game_root.join("modloader");
        fs::create_dir_all(&modloader).fixture("create fixture");
        let mut entries = Vec::new();
        for (load_order, id) in ["cara", "carb"].into_iter().enumerate()
        {
            let config = game_root.join(".sa-mod-manager").join("mods").join(id).join("mod.json");
            let target = format!("modloader/{id}");
            write_test_mod_config(
                &config,
                id,
                &game_root.join("sources").join(id),
                TestModConfigRoot {
                    source: "payload",
                    target: &target,
                },
            );
            let load_order = i32::try_from(load_order).fixture("a small load order");
            let entry = test_profile_entry(id, TestModState::Enabled, load_order, &config);
            entries.push(entry);
        }
        // literal: allow: the fixture value is the specimen under judgment
        let pinned: BTreeMap<String, i32> = [("cara".to_string(), 150)].into_iter().collect();
        let rendered = super::render_profile_modloader_ini(
            "",
            "default",
            super::ModloaderRender {
                entries: &entries,
                folder_overrides: &pinned,
                ignore_files: &[],
                modloader_root: &modloader,
            },
        )
        .fixture("render profile")
        .fixture("the profile is rendered");
        let limit = crate::planning::run::modloader_priority_limit(&rendered);
        let priorities = crate::planning::parse_modloader_priorities_for(&rendered, "SAMM_default");
        let pinned_folder = priorities.by_folder.get("cara").copied().unwrap_or_default();
        let later_folder = priorities.by_folder.get("carb").copied().unwrap_or_default();
        assert!(
            pinned_folder > later_folder,
            "the pinned folder outranks the later one: cara {pinned_folder}, carb {later_folder}\n{rendered}"
        );
        assert!(pinned_folder <= limit, "ModLoader keeps the pin under the ini's limit {limit}:\n{rendered}");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }
