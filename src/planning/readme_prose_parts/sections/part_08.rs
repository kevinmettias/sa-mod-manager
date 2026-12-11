
    #[test]
    fn a_clean_game_requirement_names_the_user_install()
    {
        assert_eq!(
            clean_game_requirement("you need a clean copy of gta san andreas for installation this mod").as_deref(),
            Some("clean game install")
        );
        assert_eq!(
            clean_game_requirement("requires an unmodified game").as_deref(),
            Some("clean game install")
        );
        assert_eq!(clean_game_requirement("you need openiv to install"), None);
    }
