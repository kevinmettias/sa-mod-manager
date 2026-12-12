
    #[test]
    fn a_live_package_inside_the_game_is_recognized()
    {
        let root = Path::new("F:/Games/SA");
        assert!(is_package_live_inside_game(
            root,
            Path::new("F:/Games/SA/modloader/SkyGfx")
        ));
        assert!(is_package_live_inside_game(
            root,
            Path::new(r"F:\Games\SA\modloader\SkyGfx")
        ));
        assert!(!is_package_live_inside_game(
            root,
            Path::new("E:/Mods/GTa Sa/SkyGfx.7z")
        ));
        assert!(!is_package_live_inside_game(
            root,
            Path::new("F:/Games/SA2/Mod")
        ));
    }
