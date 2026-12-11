
    #[test]
    fn package_identity_keeps_folder_dots_and_ignores_case_and_separators()
    {
        let name = |text: &str| package_identity_name(Path::new(text));
        assert_ne!(name("D:/mods/HD.Weapons"), name("D:/mods/HD.Vehicles"));
        assert_ne!(name("D:/mods/Машины.7z"), name("D:/mods/Оружие.7z"));
        assert_eq!(name("D:/mods/My Mod.zip"), name("E:/downloads/my_mod.zip"));
        assert_eq!(name("D:/mods/SkyGfx.7z"), name("D:/mods/SkyGfx"));
    }
