    #[test]
    fn the_safe_fixes_wait_for_a_live_run_even_with_nothing_to_prune()
    {
        // `doctor --fix` takes the run lock before it reads modloader.ini and
        // holds it through the catalog fixes, which edit the active profile.
        // The UI's copy took the lock only around the ini write, so with
        // nothing to prune it read the ini and changed the profile under a
        // live run.
        let game_root = test_root("ui_safe_fixes_live_run");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write exe");
        fs::create_dir_all(game_root.join("modloader")).fixture("create modloader");
        fs::write(
            game_root.join("modloader").join("modloader.ini"),
            "[Folder.Config]\nProfile = Default\n",
        )
        .fixture("write ini");
        let profile = ProfileJson {
            name: "default".to_string(),
            ..Default::default()
        };
        write_profile_json(&game_root, &profile).fixture("write profile");
        let live_run = crate::planning::acquire_run_lock(&game_root).fixture("a live run holds the lock");

        let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());
        ui.apply_doctor_fixes();

        assert!(ui.last_error.is_some(), "the fixes wait for the live run: {}", ui.status);
        drop(live_run);
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn a_ui_launch_activates_the_managed_modloader_profile_the_run_wrote()
    {
        // The run writes the profile's ModLoader priorities, IgnoreMods and
        // IgnoreFiles into a managed `SAMM_<profile>` section; only `-modprof`
        // makes ModLoader use it. `prepare-run --launch` passed it, the UI's
        // Play never did, so ModLoader ran the user's own profile instead.
        let game_root = test_root("ui_launch_modprof");
        fs::create_dir_all(game_root.join("modloader")).fixture("create fixture");
        fs::write(
            game_root.join("modloader").join("modloader.ini"),
            "[Folder.Config]\nProfile = Default\n\n[Profiles.SAMM_default.Priority]\nmy_mod = 60\n",
        )
        .fixture("write fixture");

        use crate::ui::actions::launch_arguments_after_run;
        let launched = launch_arguments_after_run(&game_root, "default", vec!["-windowed".to_string()]);

        assert_eq!(
            launched,
            vec!["-windowed".to_string(), "-modprof".to_string(), "SAMM_default".to_string()]
        );
        let own_choice = launch_arguments_after_run(&game_root, "default", vec!["-nomods".to_string()]);
        assert_eq!(own_choice, vec!["-nomods".to_string()], "the user's own mode wins");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }


    #[test]
    fn after_a_profile_is_deleted_or_renamed_the_ui_holds_the_selected_profiles_state()
    {
        // The action's own reload ran under the old name. A deleted or renamed
        // profile no longer exists, so the reload fell back to the first
        // profile (`classic`), and only then did the picker move: the UI
        // showed `classic`'s mods and separators under the new name, and the
        // next separator edit wrote them into that profile.
        let game_root = test_root("ui_profile_reselect");
        crate::workspace::ensure_state(&game_root).fixture("create state");
        for name in after_a_profile_is_deleted_or_renamed_the_ui_holds_the_selected_profiles_state_cases()
        {
            crate::workspace::create_profile(&game_root, name).fixture("create profile");
        }
        let state = crate::reporting::state_directory(&game_root);
        let separator = crate::workspace::Separator {
            id: "s1".to_string(),
            name: "Classic visuals".to_string(),
            position: 0,
        };
        crate::workspace::write_separators(&state, "classic", &[separator]).fixture("write separators");
        let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());
        ui.selected_profile = "zz".to_string();
        ui.refresh();

        ui.delete_selected_profile("zz");

        assert_eq!(ui.selected_profile, "default");
        assert_eq!(
            ui.state.selected_profile.as_ref().map(|profile| profile.name.as_str()),
            Some("default")
        );
        assert!(ui.separators.is_empty(), "default has no separators");

        ui.selected_profile = "classic".to_string();
        ui.refresh();
        ui.inputs.profiles.rename = "renamed".to_string();
        ui.rename_selected_profile();

        assert_eq!(ui.selected_profile, "renamed");
        assert_eq!(
            ui.state.selected_profile.as_ref().map(|profile| profile.name.as_str()),
            Some("renamed")
        );
        assert_eq!(ui.separators.len(), 1, "the renamed profile's own separators");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }


    /// Cases for `after_a_profile_is_deleted_or_renamed_the_ui_holds_the_selected_profiles_state`, declared apart from the logic that reads them.
    fn after_a_profile_is_deleted_or_renamed_the_ui_holds_the_selected_profiles_state_cases() -> Vec<&'static str>
    {
        return vec!["classic", "zz"];
    }
    #[cfg(windows)]
    #[test]
    fn a_pending_run_whose_process_id_was_reused_can_be_cleaned_up()
    {
        // Windows gives a closed program's id to a program it starts later, so
        // once the game closed (or the machine restarted under it) the id a
        // pending run recorded can name an unrelated program. Judged by the id
        // alone, that program kept the run "running": its cleanup was blocked
        // until the unrelated program exited, and the game folder stayed modded.
        let game_root = test_root("pending_run_reused_pid");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("run-default-reused.journal");
        let materialized = game_root.join("CLEO").join("reused.cs");
        fs::create_dir_all(journal.parent().fixture("journal folder")).fixture("create the journal folder");
        fs::create_dir_all(materialized.parent().fixture("CLEO folder")).fixture("create the CLEO folder");
        fs::write(&materialized, "script").fixture("write the run's file");
        fs::write(
            &journal,
            format!(
                "version=1\nmode=ephemeral-run\nnew={}\n",
                escape_value(&materialized.display().to_string())
            ),
        )
        .fixture("write the run journal");
        let mut game = spawn_waiting_program();
        let game_pid = game.id();
        remember_pending_run(&game_root, &journal, Some(game_pid)).fixture("remember the run");
        game.kill().fixture("close the game");
        game.wait().fixture("the game closed");
        drop(game);
        // The game's id now names another program.
        let mut unrelated = spawn_waiting_program();
        let record_path = super::pending_record_path(&game_root, &journal);
        let record = fs::read_to_string(&record_path)
            .fixture("read the pending record")
            .replace(&format!("pid={game_pid}\n"), &format!("pid={}\n", unrelated.id()));
        fs::write(&record_path, record).fixture("the record names the reused id");

        let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());
        let status = ui.pending_runs[0].status;
        let detail = ui.pending_runs[0].detail.clone();
        let pending = ui.pending_runs[0].clone();
        ui.cleanup_pending_run_record(pending);
        let cleaned = !materialized.exists();
        let ui_status = ui.status.clone();

        let _ = unrelated.kill();
        let _ = unrelated.wait();
        remove_directory_if_exists(&game_root).fixture("remove the fixture");
        assert_eq!(status, PendingRunStatus::Stale, "{detail}");
        assert!(cleaned, "the run is cleaned up: {ui_status}");
    }

    #[cfg(windows)]
    fn spawn_waiting_program() -> std::process::Child
    {
        return std::process::Command::new("ping")
            .args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .fixture("start a program that waits");
    }

    #[test]
    fn launch_args_typed_with_quotes_keep_a_spaced_argument_whole()
    {
        // The Play tab split typed launch arguments at every space, so
        // `-mod "Real Skybox"` became `-mod`, `"Real` and `Skybox"`: the
        // game got a ModLoader mod name that does not exist.
        let game_root = test_root("ui_launch_args_quotes");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());
        ui.selected_profile = "default".to_string();
        ui.inputs.launch_args = r#"-mod "Real Skybox" -windowed"#.to_string();

        ui.save_launch_args();

        let profile = read_profile_json(
            &state_directory(&game_root).join("profiles").join("default.json"),
        )
        .fixture("read profile");
        assert_eq!(
            profile.launch_args,
            vec!["-mod".to_string(), "Real Skybox".to_string(), "-windowed".to_string()],
            "status: {}",
            ui.status
        );
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[cfg(windows)]
    #[test]
    fn the_play_tab_cleans_up_after_the_game_a_launcher_handed_off_to()
    {
        // The Play tab cleaned the run up as soon as the process it started
        // exited. A launcher, or a game Steam or the Rockstar launcher
        // restarts, exits at once and the game runs on in another process:
        // its mods were taken away under it.
        let game_root = test_root("ui_launch_handoff");
        let shell = env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string());
        fs::copy(&shell, game_root.join("gta_sa.exe")).fixture("the stand-in game");
        let StaleUiRun { journal, materialized } = stale_ui_run(&game_root, "run-default-901.journal");
        let mut game = Command::new(game_root.join("gta_sa.exe"))
            .args(["/C", "ping", "-n", "4", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .fixture("the game the launcher handed off to");
        let launcher_exit = Command::new(&shell).args(["/C", "exit", "0"]).status().fixture("the launcher exits");
        let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());
        ui.pending_journal = Some(journal.clone());

        ui.handle_game_exit(launcher_exit);
        ui.cleanup_finished_pending_runs();

        assert!(materialized.exists(), "the run stays while the game runs: {}", ui.status);
        game.wait().fixture("the game closes");
        // literal: allow: the fixture value is the specimen under judgment
        std::thread::sleep(crate::game_launch::handoff_grace() + Duration::from_millis(500)); // flakiness: allow: the sleep covers the launch handoff grace so cleanup can observe the game exit it then asserts
        ui.cleanup_finished_pending_runs();
        assert!(!materialized.exists(), "and is cleaned up once it has closed: {}", ui.status);
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn a_version_rollback_on_the_ui_rebuilds_the_environment_it_changes()
    {
        // The rollback held the run lock while it rebuilt the active
        // profile's environment, and the rebuild takes that lock too: it was
        // refused as "another run is already in progress" and the environment
        // kept launching the version the user had just rolled back.
        let root = test_root("ui_rollback_env");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("game");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("exe");
        let package = root.join("Pack");
        let payload = package.join("modloader").join("pack").join("a.dff");
        fs::create_dir_all(payload.parent().fixture("payload dir")).fixture("payload dir");
        fs::write(&payload, b"one").fixture("version one");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let import = || {
            crate::workspace::import_package_with_options(
                &package,
                // literal: allow: the fixture value is the specimen under judgment
                &options,
                crate::workspace::OptionSelection::DeclaredOnly,
                crate::workspace::RootRefresh::Keep,
            )
            .fixture("import");
        };
        import();
        let mod_id = package_id(&package);
        let config = state_directory(&game_root).join("mods").join(&mod_id).join("mod.json");
        crate::workspace::add_mod_to_profile_json(&game_root, "default", &config).fixture("add to profile");
        fs::write(&payload, b"two").fixture("version two");
        import();
        let built = crate::workspace::build_environment(&game_root, "default").fixture("build");
        let deployed = collect_files_recursive(Path::new(&built.environment_root))
            .fixture("list the environment")
            .into_iter()
            .find(|file| file.file_name().is_some_and(|name| name == "a.dff"))
            .fixture("the mod is deployed");
        assert_eq!(fs::read_to_string(&deployed).fixture("deployed"), "two");
        let key = list_mod_versions(&game_root, &mod_id)
            .fixture("versions")
            .last()
            .fixture("a captured version")
            .key
            .clone();
        let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());

        ui.rollback_mod_now(&mod_id, &key);

        assert_eq!(
            fs::read_to_string(&deployed).fixture("deployed after rollback"),
            "one",
            "the environment launches the restored version: {}",
            ui.status
        );
        remove_directory_if_exists(&root).fixture("remove fixture");
    }


    #[test]
    fn stacked_finished_runs_are_cleaned_up_newest_first()
    {
        // Finished runs were cleaned up in journal-name order, the oldest
        // first. The earlier run's script had been replaced by the later run,
        // so its cleanup refused, the loop stopped, and the game folder stayed
        // modded on every pass.
        for bulk in stacked_finished_runs_are_cleaned_up_newest_first_cases()
        {
            let StackedRuns { root, deployed } =
                stacked_finished_runs(if bulk { "ui_stacked_bulk" } else { "ui_stacked_auto" });
            let game_root = root.join("game");
            let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());

            if bulk
            {
                ui.cleanup_stale_pending_runs();
            }
            else
            {
                ui.cleanup_finished_pending_runs();
            }

            assert!(!deployed.exists(), "both runs are undone: {}", ui.status);
            assert!(load_pending_run_records(&game_root).fixture("records").is_empty(), "{}", ui.status);
            remove_directory_if_exists(&root).fixture("remove fixture");
        }
    }


    /// Cases for `stacked_finished_runs_are_cleaned_up_newest_first`, declared apart from the logic that reads them.
    fn stacked_finished_runs_are_cleaned_up_newest_first_cases() -> Vec<bool>
    {
        return vec![false, true];
    }
    /// Two finished runs stacked in the game folder: the later one replaced the
    /// earlier one's script, and both wait in the pending-run list.
    struct StackedRuns
    {
        root: PathBuf,
        deployed: PathBuf,
    }

    fn stacked_finished_runs(name: &str) -> StackedRuns
    {
        let root = test_root(name);
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("game");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("exe");
        let package = root.join("Pack");
        let script = package.join("CLEO").join("pack.cs");
        fs::create_dir_all(script.parent().fixture("CLEO")).fixture("create CLEO");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let import = || {
            crate::workspace::import_package_with_options(
                &package,
                &options,
                crate::workspace::OptionSelection::DeclaredOnly,
                crate::workspace::RootRefresh::Keep,
            )
            .fixture("import");
        };
        fs::write(&script, b"one").fixture("version one");
        import();
        let config = state_directory(&game_root).join("mods").join(package_id(&package)).join("mod.json");
        crate::workspace::add_mod_to_profile_json(&game_root, "default", &config).fixture("add to profile");
        let first = crate::planning::prepare_run(&game_root, "default", crate::planning::PrepareRunOptions::default())
            .fixture("the first run");
        // Journals are named by the second they start in; the later run's
        // name then sorts after the earlier one's.
        // literal: allow: the fixture value is the specimen under judgment
        std::thread::sleep(Duration::from_millis(1100)); // flakiness: allow: the sleep covers the launch handoff grace so cleanup can observe the game exit it then asserts
        fs::write(&script, b"two").fixture("version two");
        import();
        // literal: allow: the fixture value is the specimen under judgment
        let second = crate::planning::prepare_run(&game_root, "default", crate::planning::PrepareRunOptions::default())
            .fixture("the second run, stacked on the first");
        let deployed = game_root.join("CLEO").join("pack.cs");
        assert_eq!(fs::read_to_string(&deployed).fixture("deployed"), "two");
        for journal in [&first.journal, &second.journal]
        {
            remember_pending_run(&game_root, Path::new(journal), Some(u32::MAX)).fixture("remember the run");
        }
        return StackedRuns { root, deployed };
    }
