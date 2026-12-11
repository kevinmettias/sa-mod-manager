
    #[test]
    fn only_a_launcher_that_is_the_game_executable_is_accepted()
    {
        let direct = PathBuf::from("C:/games/gta_sa.exe");
        assert!(launcher_is_direct_game("gta_sa.exe", Some(&direct)));
        assert!(launcher_is_direct_game("GTA_SA.EXE", Some(&direct)));
        assert!(!launcher_is_direct_game("PlayGTAIV.exe", Some(&direct)));
        assert!(!launcher_is_direct_game("gta_sa.exe", None));
    }
