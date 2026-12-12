
    #[test]
    fn only_a_launcher_that_is_the_game_executable_is_accepted()
    {
        let direct = PathBuf::from("C:/games/gta_sa.exe");
        assert!(is_direct_game_launcher("gta_sa.exe", Some(&direct)));
        assert!(is_direct_game_launcher("GTA_SA.EXE", Some(&direct)));
        assert!(!is_direct_game_launcher("PlayGTAIV.exe", Some(&direct)));
        assert!(!is_direct_game_launcher("gta_sa.exe", None));
    }
