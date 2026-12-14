    #[test]
    fn settings_the_game_and_its_plugins_save_do_not_stop_the_next_launch()
    {
        // ReShade rewrites ReShade.ini and the active preset as the player
        // tunes it, ENB saves enbseries.ini from its menu, and a plugin saves
        // its own ini (a windowed-mode ASI on exit). Verification hashed each
        // one as an invariant, so after one session the environment no longer
        // verified, every launch refused it, and only a rebuild (which threw
        // the settings away) started the game again. An ASI loader's own ini
        // decides what code loads and nothing a session runs rewrites it, so it
        // still counts.
        let root = fixture();
        fs::create_dir_all(root.join("scripts")).fixture("create scripts");
        let settings = ["ReShade.ini", "MyPreset.ini", "enbseries.ini", "scripts/wndmode.ini"];
        for name in settings
        {
            fs::write(root.join(name), b"[Settings]\nValue=0\n").fixture("write a settings file");
        }
        fs::write(root.join("dinput8.ini"), b"[globalsets]\nloadplugins=1\n").fixture("write the loader ini");
        build_environment(&root, "p").fixture("build");
        let env = environment_root(&root, "p");
        for name in settings
        {
            fs::write(env.join(name), b"[Settings]\nValue=1\n").fixture("save settings in game");
        }

        let verify = verify_environment(&root, "p").fixture("verify");
        assert!(verify.ok, "changed: {:?}", verify.changed);
        let quick = verify_environment_fast(&root, "p").fixture("verify before launch");
        assert!(quick.ok, "the launch check passes: {:?}", quick.changed);

        fs::write(env.join("dinput8.ini"), b"[globalsets]\nloadplugins=0\n").fixture("edit the loader ini");
        let verify = verify_environment(&root, "p").fixture("verify");
        assert!(!verify.ok, "the loader ini is still an invariant");
        assert_eq!(verify.changed, vec!["dinput8.ini".to_string()]);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
