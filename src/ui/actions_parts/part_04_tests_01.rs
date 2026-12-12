    use super::{OTHER_TEST_PID, TEST_PENDING_PID, TEST_PID, forget_pending_run, load_pending_run_records, is_pending_run_match_for_current_session, readme_proposal_from_instruction, readme_copy_install_root, remember_pending_run, validate_install_root};
    use crate::prelude::*;
    use crate::ui::actions::{PendingRunRecord, PendingRunStatus, ReadmeCopyInstallRoot, ReadmeProposalState};
    use crate::ui::san_andreas_mod_ui::SanAndreasModUi;

    #[test]
    fn pending_run_records_survive_reload_and_can_be_forgotten()
    {
        let game_root = test_root("pending_run_records");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("run-default-123.journal");
        fs::create_dir_all(journal.parent().fixture("the test fixture is created before this assertion reads it")).fixture("the test fixture is created before this assertion reads it");
        let materialized = game_root.join("CLEO").join("gravityfix.cs");
        fs::create_dir_all(materialized.parent().fixture("the test fixture is created before this assertion reads it")).fixture("the test fixture is created before this assertion reads it");
        fs::write(&materialized, "script").fixture("the test fixture is created before this assertion reads it");
        fs::write(
            &journal,
            format!(
                "version=1\nmode=ephemeral-run\nnew={}\n",
                escape_value(&materialized.display().to_string())
            ),
        )
        .fixture("the test fixture is created before this assertion reads it");

        remember_pending_run(&game_root, &journal, Some(TEST_PID)).fixture("the test fixture is created before this assertion reads it");
        let records = load_pending_run_records(&game_root).fixture("the test fixture is created before this assertion reads it");

        assert_eq!(records.len(), 1);
        assert_eq!(records[0].journal, journal);
        assert_eq!(records[0].pid, Some(TEST_PID));

        forget_pending_run(&game_root, &journal).fixture("the test fixture is created before this assertion reads it");
        assert!(load_pending_run_records(&game_root).fixture("the test fixture is created before this assertion reads it").is_empty());
        remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn stale_pending_runs_are_bulk_cleaned_after_validation()
    {
        let game_root = test_root("stale_pending_cleanup");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("run-default-456.journal");
        let materialized = game_root.join("modloader").join("test").join("file.txt");
        fs::create_dir_all(journal.parent().fixture("the test fixture is created before this assertion reads it")).fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(materialized.parent().fixture("the test fixture is created before this assertion reads it")).fixture("the test fixture is created before this assertion reads it");
        fs::write(&materialized, "payload").fixture("the test fixture is created before this assertion reads it");
        fs::write(
            &journal,
            format!(
                "version=1\nmode=ephemeral-run\nnew={}\n",
                escape_value(&materialized.display().to_string())
            ),
        )
        .fixture("the test fixture is created before this assertion reads it");
        remember_pending_run(&game_root, &journal, Some(u32::MAX)).fixture("the test fixture is created before this assertion reads it");

        let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());
        assert_eq!(ui.pending_runs.len(), 1);
        assert_eq!(ui.pending_runs[0].status, PendingRunStatus::Stale);

        ui.cleanup_stale_pending_runs();

        assert!(!materialized.exists());
        assert!(load_pending_run_records(&game_root).fixture("the test fixture is created before this assertion reads it").is_empty());
        remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn pending_run_watcher_auto_cleans_finished_pid_backed_runs()
    {
        let game_root = test_root("pending_run_watcher_cleanup");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("run-default-789.journal");
        let materialized = game_root.join("CLEO").join("watcher.cs");
        fs::create_dir_all(journal.parent().fixture("the test fixture is created before this assertion reads it")).fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(materialized.parent().fixture("the test fixture is created before this assertion reads it")).fixture("the test fixture is created before this assertion reads it");
        fs::write(&materialized, "script").fixture("the test fixture is created before this assertion reads it");
        fs::write(
            &journal,
            format!(
                "version=1\nmode=ephemeral-run\nnew={}\n",
                escape_value(&materialized.display().to_string())
            ),
        )
        .fixture("the test fixture is created before this assertion reads it");
        remember_pending_run(&game_root, &journal, Some(u32::MAX)).fixture("the test fixture is created before this assertion reads it");

        let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());
        ui.last_pending_watch = Instant::now() - Duration::from_secs(STALE_WATCH_SECS);
        ui.tick_pending_run_watcher();

        assert!(!materialized.exists());
        assert!(load_pending_run_records(&game_root).fixture("the test fixture is created before this assertion reads it").is_empty());
        assert!(ui.status.contains("auto-cleaned 1"));
        remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn play_rolls_back_when_the_pending_run_record_cannot_be_written()
    {
        // Play materializes the profile, then records the pending run that
        // lets a later session clean it up. A failed record write returned the
        // error as is: the game folder stayed modded with no record and no
        // rollback. (pending-runs/ is a plain file here, so the write fails.)
        let game_root = test_root("play_record_failure");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write exe");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(source.join("payload").join("m.txt"), b"m").fixture("write fixture");
        let config = game_root.join(".sa-mod-manager").join("mods").join("m").join("mod.json");
        fs::create_dir_all(config.parent().fixture("parent")).fixture("create fixture");
        let mod_json = serde_json::json!({
            "version": 1, "id": "m", "package": source.display().to_string(),
            "source_root": source.display().to_string(), "enabled": true,
            "install_roots": [{"source": "payload", "target": "modloader/m", "kind": "modloader", "enabled": true}]
        });
        fs::write(&config, mod_json.to_string()).fixture("write config");
        let profile = serde_json::json!({
            "version": 1, "name": "default",
            "mods": [{"id": "m", "enabled": true, "load_order": SAMPLE_LOAD_ORDER, "config": config.display().to_string()}]
        });
        let profiles = game_root.join(".sa-mod-manager").join("profiles");
        fs::create_dir_all(&profiles).fixture("create profiles");
        fs::write(profiles.join("default.json"), profile.to_string()).fixture("write profile");
        fs::write(game_root.join(".sa-mod-manager").join("pending-runs"), b"not a directory")
            .fixture("block the pending-run records");

        let result = super::materialize_and_launch_profile(super::LaunchProfileRequest {
        game_root: &game_root,
        profile: "default",
        activate: false,
        variant: None,
        force: false,
    });

        assert!(result.is_err(), "the record failure is reported");
        assert!(
            !game_root.join("modloader").join("m").join("m.txt").exists(),
            "the materialized profile is rolled back"
        );
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn the_pending_run_watcher_waits_for_a_run_another_process_holds()
    {
        // The watcher rolled stale runs back without the run lock, so it could
        // undo files while a CLI run (holding the lock) was materializing or
        // its game was running over identical content.
        let game_root = test_root("pending_run_watcher_lock");
        let StaleUiRun { journal: _journal, materialized } = stale_ui_run(&game_root, "run-default-790.journal");
        let other_process = acquire_run_lock(&game_root).fixture("another run holds the lock");

        let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());
        ui.last_pending_watch = Instant::now() - Duration::from_secs(STALE_WATCH_SECS);
        ui.tick_pending_run_watcher();

        assert!(materialized.exists(), "nothing is rolled back under another run's lock");
        assert_eq!(load_pending_run_records(&game_root).fixture("records").len(), 1);
        drop(other_process);
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn a_later_successful_cleanup_releases_the_sessions_run_lock()
    {
        // The session holds the run lock for its game. When cleanup at game
        // exit failed and a later retry (the watcher, or Clean) succeeded, the
        // lock was never released: every later Play, import or CLI command
        // failed with "another run is already in progress" until restart.
        let game_root = test_root("pending_run_lock_release");
        let StaleUiRun { journal, materialized } = stale_ui_run(&game_root, "run-default-791.journal");
        let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());
        ui.pending_journal = Some(journal.clone());
        ui.active_run = Some(crate::ui::san_andreas_mod_ui::ActiveRun {
            journal: journal.clone(),
            txid: "run-default-791".to_string(),
            profile: "default".to_string(),
            launch_args: Vec::new(),
            started_unix: 0,
            _run_lock: Some(acquire_run_lock(&game_root).fixture("the session's lock")),
        });

        ui.last_pending_watch = Instant::now() - Duration::from_secs(STALE_WATCH_SECS);
        ui.tick_pending_run_watcher();

        assert!(!materialized.exists(), "the retry cleaned the run");
        assert!(ui.active_run.is_none(), "the session's run is over");
        drop(acquire_run_lock(&game_root).fixture("the run lock is free again"));
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn readme_proposals_expose_confidence_review_states()
    {
        // Explicit thresholds keep the classification independent of any local
        // config the developer may have set.
        let thresholds = crate::settings::ReadmeThresholds::default();
        let high = test_readme_instruction(ReadmeAction::Copy, CONFIDENCE_HIGH);
        let medium = test_readme_instruction(ReadmeAction::Copy, CONFIDENCE_MEDIUM);
        let low = test_readme_instruction(ReadmeAction::Copy, CONFIDENCE_LOW);

        assert_eq!(
            readme_proposal_from_instruction(&high, thresholds).review_state,
            ReadmeProposalState::AutoSelected
        );
        assert_eq!(
            readme_proposal_from_instruction(&medium, thresholds).review_state,
            ReadmeProposalState::NeedsReview
        );
        assert_eq!(
            readme_proposal_from_instruction(&low, thresholds).review_state,
            ReadmeProposalState::WarningOnly
        );
    }

    fn test_readme_instruction(action: ReadmeAction, confidence: f32) -> ReadmeInstruction
    {
        return ReadmeInstruction {
            source_readme: "README.txt".to_string(),
            line_number: SAMPLE_LINE,
            action,
            source: Some("CLEO".to_string()),
            target: Some("CLEO".to_string()),
            confidence,
            text: "Copy CLEO to CLEO.".to_string(),
            normalized_text: "copy cleo to cleo".to_string(),
            confidence_reasons: vec!["test reason".to_string()],
        };
    }

    #[test]
    fn launch_guard_allows_only_current_session_running_pending_record()
    {
        let current = PendingRunRecord {
            journal: PathBuf::from("current.journal"),
            pid: Some(TEST_PENDING_PID),
            status: PendingRunStatus::Running,
            detail: String::new(),
        };
        let external = PendingRunRecord {
            journal: PathBuf::from("external.journal"),
            pid: Some(OTHER_TEST_PID),
            status: PendingRunStatus::Running,
            detail: String::new(),
        };
        let stale = PendingRunRecord {
            journal: PathBuf::from("stale.journal"),
            pid: Some(TEST_PENDING_PID),
            status: PendingRunStatus::Stale,
            detail: String::new(),
        };

        assert!(is_pending_run_match_for_current_session(
            &current,
            Some(TEST_PENDING_PID)
        ));
        assert!(!is_pending_run_match_for_current_session(
            &external,
            Some(TEST_PENDING_PID)
        ));
        assert!(!is_pending_run_match_for_current_session(
            &stale,
            Some(TEST_PENDING_PID)
        ));
        assert!(!is_pending_run_match_for_current_session(&current, None));
    }

    #[test]
    fn zero_pid_is_not_running()
    {
        assert!(!crate::game_launch::is_program_running_as(0, None));
    }

    #[test]
    fn install_root_validation_rejects_escapes_and_empties()
    {
        let valid = ModInstallRootJson {
            source: "files/CLEO".to_string(),
            target: "CLEO".to_string(),
            kind: "cleo".to_string(),
            enabled: true,
            optional: false,
        };
        assert!(validate_install_root(&valid).is_ok());

        let empty_source = ModInstallRootJson {
            source: "   ".to_string(),
            ..valid.clone()
        };
        assert!(validate_install_root(&empty_source).is_err());

        let escaping_source = ModInstallRootJson {
            source: "../evil".to_string(),
            ..valid.clone()
        };
        assert!(validate_install_root(&escaping_source).is_err());

        let escaping_target = ModInstallRootJson {
            target: "../../outside".to_string(),
            ..valid.clone()
        };
        assert!(validate_install_root(&escaping_target).is_err());
    }

    #[test]
    fn an_accepted_readme_proposal_lands_where_the_automatic_import_puts_it()
    {
        // Accepting a proposal is meant to be indistinguishable from the same
        // instruction found automatically. It resolved targets through San
        // Andreas templates alone, so `maps -> data` became the game root
        // instead of the mod's own ModLoader folder.
        let sa = test_root("accept-readme-sa");
        fs::write(sa.join("gta_sa.exe"), b"exe").fixture("the test fixture is created before this assertion reads it");
        let data = readme_copy_install_root(ReadmeCopyInstallRoot {
            source: "maps",
            target: "data",
            package_id: "p",
            game_root: &sa,
        });
        assert_eq!(data.target, format!("modloader/{}/data", crate::settings::modloader_folder_name("p")));
        let gta_v = test_root("accept-readme-gtav");
        fs::write(gta_v.join("GTA5.exe"), b"exe").fixture("the test fixture is created before this assertion reads it");
        let plugins = readme_copy_install_root(ReadmeCopyInstallRoot {
            source: "Plugin",
            target: "plugins",
            package_id: "p",
            game_root: &gta_v,
        });
        assert_eq!(plugins.target, "plugins", "a GTA V plugin folder is not the game root");
        remove_directory_if_exists(&sa).fixture("the test fixture is created before this assertion reads it");
        remove_directory_if_exists(&gta_v).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn readme_accept_root_is_validated_like_manual_edits()
    {
        // A well-formed readme copy yields a root that passes validation.
        let game_root = test_root("accept-readme-validated");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("the test fixture is created before this assertion reads it");
        let good = readme_copy_install_root(ReadmeCopyInstallRoot {
            source: "files/CLEO",
            target: "CLEO",
            package_id: "gravity_fix",
            game_root: &game_root,
        });
        assert!(validate_install_root(&good).is_ok());
        // A traversal source survives normalize_path but is rejected by the same
        // check the manual editor uses, so accept and edit stay consistent.
        let escaping = readme_copy_install_root(ReadmeCopyInstallRoot {
            source: "../../evil",
            target: "CLEO",
            package_id: "gravity_fix",
            game_root: &game_root,
        });
        assert!(validate_install_root(&escaping).is_err());
        // "Copy the files into gta3.img" goes into the mod's own ModLoader
        // folder; it was classed as game-root content and installed at `.`.
        let img = readme_copy_install_root(ReadmeCopyInstallRoot {
            source: "models",
            target: crate::planning::PACKAGE_GTA3_IMG_TARGET,
            package_id: "vehicle",
            game_root: &game_root,
        });
        assert_eq!(
            img.target,
            format!("modloader/{}/gta3.img", crate::settings::modloader_folder_name("vehicle"))
        );
        assert_eq!(img.kind, "modloader");
        remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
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
        for name in ["classic", "zz"]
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
        std::thread::sleep(crate::game_launch::handoff_grace() + Duration::from_millis(500));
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
        for bulk in [false, true]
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
        std::thread::sleep(Duration::from_millis(1100));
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

    #[cfg(windows)]
    #[test]
    fn a_managed_native_launch_cleans_up_after_the_game_a_launcher_handed_off_to()
    {
        // A native launch with managed saves cleaned its run up as soon as
        // the process it started exited. A launcher, or a game Steam or the
        // Rockstar launcher restarts, exits at once while the game runs on:
        // its mods were taken away under it. Here the started executable
        // exits at once and the game (a copy of cmd waiting on ping, under
        // the same name) is already running.
        let root = test_root("ui_managed_native_handoff");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("game");
        let shell = env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string());
        fs::copy(&shell, game_root.join("gta_sa.exe")).fixture("the stand-in game");
        let package = root.join("Pack");
        let script = package.join("CLEO").join("pack.cs");
        fs::create_dir_all(script.parent().fixture("CLEO")).fixture("create CLEO");
        fs::write(&script, b"script").fixture("the mod");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        crate::workspace::import_package_with_options(
            &package,
            &options,
            crate::workspace::OptionSelection::DeclaredOnly,
            crate::workspace::RootRefresh::Keep,
        )
        .fixture("import");
        let config = state_directory(&game_root).join("mods").join(package_id(&package)).join("mod.json");
        crate::workspace::add_mod_to_profile_json(&game_root, "default", &config).fixture("add to profile");
        // The game executable itself is started and exits at once, as one
        // Steam or the Rockstar launcher restarts does.
        crate::workspace::set_profile_launch_args(
            &game_root,
            "default",
            vec!["/C".to_string(), "exit".to_string(), "0".to_string()],
        )
        .fixture("launch args");
        let saves = root.join("saves");
        fs::create_dir_all(&saves).fixture("saves");
        fs::write(saves.join("GTASAsf1.b"), b"save").fixture("a save");
        let roots = [crate::workspace::SaveRootSource { label: "saves", path: &saves }];
        crate::workspace::create_save_set(&game_root, "main", None, crate::workspace::NewSaveSetSource::Live(&roots))
            .fixture("save set");
        let session = crate::workspace::begin_save_session(crate::workspace::BeginSaveSession {
            game_root: &game_root,
            save_set: "main",
            revision: None,
            profile: "default",
            adapter: Some("gta-sa"),
            backend: "native",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .fixture("begin the session");
        let mut game = Command::new(game_root.join("gta_sa.exe"))
            .args(["/C", "ping", "-n", "4", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .fixture("the game the launcher handed off to");

        let launched = super::run_native_session_launch(
            &game_root,
            "default",
            &crate::ui::san_andreas_mod_ui::NativeLaunchSettings::default(),
            &session.session_id,
        );
        let game_still_running = game.try_wait().fixture("check the game").is_none();
        game.wait().fixture("the game closes");

        launched.fixture("the launch");
        assert!(!game_still_running, "the run is cleaned up only once the game has closed");
        assert!(!game_root.join("CLEO").join("pack.cs").exists(), "and it is cleaned up");
        crate::workspace::end_save_session(&game_root, None, crate::workspace::LiveSaves::Restore)
            .fixture("end the session");
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    #[test]
    fn play_in_a_window_the_steam_prompt_opened_hands_the_profile_back_instead_of_launching()
    {
        // Steam counts every process its launch prompt starts as the game,
        // the window included. A game started from the window left Steam
        // showing it as running after it closed, and Steam's Stop on the
        // window never finished. Play there makes the profile active and
        // closes the window; the prompt launches it.
        use eframe::egui;
        let game_root = test_root("ui_steam_prompt_play");
        crate::workspace::ensure_state(&game_root).fixture("create state");
        crate::workspace::create_profile(&game_root, "racing").fixture("create profile");
        let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());
        let handoff = crate::ui::san_andreas_mod_ui::SteamHandoff::default();
        ui.open_for_steam(Some(handoff.clone()));
        ui.selected_profile = "racing".to_string();
        ui.refresh();

        let ctx = egui::Context::default();
        let output = ctx.run(egui::RawInput::default(), |ctx| ui.run_selected_target(ctx));

        assert!(handoff.play_requested(), "{}", ui.status);
        assert_eq!(read_active_profile(&game_root), "racing");
        assert!(ui.task.is_none() && ui.game_child.is_none(), "nothing starts from the window");
        let closes = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .is_some_and(|viewport| viewport.commands.contains(&egui::ViewportCommand::Close));
        assert!(closes, "the window closes so the prompt can launch");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    fn stale_ui_run(game_root: &Path, name: &str) -> StaleUiRun
    {
        let journal = game_root.join(".sa-mod-manager").join("journals").join(name);
        let materialized = game_root.join("CLEO").join(format!("{name}.cs"));
        fs::create_dir_all(journal.parent().fixture("parent")).fixture("create fixture");
        fs::create_dir_all(materialized.parent().fixture("parent")).fixture("create fixture");
        fs::write(&materialized, "script").fixture("write fixture");
        fs::write(
            &journal,
            format!(
                "version=1\nmode=ephemeral-run\nnew={}\n",
                escape_value(&materialized.display().to_string())
            ),
        )
        .fixture("write fixture");
        remember_pending_run(game_root, &journal, Some(u32::MAX)).fixture("remember the run");
        return StaleUiRun { journal, materialized };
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
        return root;
    }

    fn test_preferences() -> crate::ui::preferences::UiPreferences
    {
        return crate::ui::preferences::UiPreferences::default();
    }

    fn remove_directory_if_exists(path: &Path) -> Result<(), AppError>
    {
        if path.exists()
        {
            fs::remove_dir_all(path)?;
        }
        return Ok(());
    }
