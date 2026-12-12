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
        // The stand-in game is a copied executable: Windows (or a scanner)
        // can hold it a moment after its process exits, so a single removal
        // failed the test now and then with "Access is denied".
        crate::test_support::remove_fixture_tree(&root);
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

        assert!(handoff.is_play_requested(), "{}", ui.status);
        assert_eq!(read_active_profile(&game_root), "racing");
        assert!(ui.task.is_none() && ui.game_child.is_none(), "nothing starts from the window");
        let closes = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .is_some_and(|viewport| viewport.commands.contains(&egui::ViewportCommand::Close));
        assert!(closes, "the window closes so the prompt can launch");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    fn test_preferences() -> crate::ui::preferences::UiPreferences
    {
        return crate::ui::preferences::UiPreferences::default();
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

    fn remove_directory_if_exists(path: &Path) -> Result<(), AppError>
    {
        if path.exists()
        {
            fs::remove_dir_all(path)?;
        }
        return Ok(());
    }
