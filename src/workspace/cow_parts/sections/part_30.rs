
    #[test]
    fn verify_ignores_logs_and_crash_dumps_the_game_writes()
    {
        let root = fixture();
        fs::write(root.join("game.log"), b"first session").fixture("write base log");
        fs::write(root.join("crash.dmp"), b"first dump").fixture("write base dump");
        fs::write(root.join("juiced.ini"), b"[Main]\nFPS=0").fixture("write game config");
        fs::write(root.join("debug.txt"), b"first run").fixture("write debug log");
        build_environment(&root, "p").fixture("build");
        let env = environment_root(&root, "p");
        fs::write(env.join("game.log"), b"second session").fixture("append log");
        fs::write(env.join("crash.dmp"), b"second dump").fixture("replace dump");
        fs::write(env.join("juiced.ini"), b"[Main]\nFPS=1").fixture("rewrite game config");
        fs::write(env.join("debug.txt"), b"second run").fixture("append debug log");
        let verify = verify_environment(&root, "p").fixture("verify");
        assert!(verify.ok, "changed: {:?}", verify.changed);
        assert!(verify.changed.is_empty());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
