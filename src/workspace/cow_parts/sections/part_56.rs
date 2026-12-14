    #[test]
    fn a_rebuild_keeps_the_script_saves_written_during_play()
    {
        // CLEO keeps a script's state for each game save slot in
        // CLEO/cleo_saves, inside the game folder, so a session in an
        // environment wrote it into the environment. A rebuild (any profile
        // change) moved the old environment to the trash, script saves
        // included, and the trash keeps only the last few environments: a
        // script mod's progress was lost. A game save itself lives outside the
        // game folder and is not affected.
        let root = fixture();
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        build_environment(&root, "p").fixture("build");
        let saves = environment_root(&root, "p").join("CLEO").join("cleo_saves");
        fs::create_dir_all(&saves).fixture("the game creates the folder");
        fs::write(saves.join("cs0_0.sav"), b"script state").fixture("a script saves");

        rebuild_environment(&root, "p").fixture("rebuild");

        let kept = environment_root(&root, "p").join("CLEO").join("cleo_saves").join("cs0_0.sav");
        assert_eq!(fs::read(&kept).ok().as_deref(), Some(&b"script state"[..]), "the script save is carried over");
        let stash = state_directory(&root).join("tmp");
        let leftovers = collect_files_recursive(&stash).unwrap_or_default();
        assert!(leftovers.is_empty(), "no carried copy is left behind: {leftovers:?}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
