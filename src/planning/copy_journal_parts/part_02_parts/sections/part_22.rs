
    #[test]
    fn install_root_layout_matches_folder_and_single_file_rules()
    {
        let source = Path::new("C:/mods/source");
        let file = Path::new("C:/mods/source/scripts/a.cs");
        let folder_relative = install_root_relative(file, source, RootShape::Tree);
        assert_eq!(
            folder_relative.to_string_lossy().replace('\\', "/"),
            "scripts/a.cs"
        );
        let folder_destination = install_root_destination(file, source, Path::new("C:/game"), RootShape::Tree);
        assert_eq!(
            folder_destination
                .to_string_lossy()
                .replace('\\', "/"),
            "C:/game/scripts/a.cs"
        );

        let single = Path::new("C:/mods/source/Plugin.asi");
        assert_eq!(
            install_root_relative(single, single, RootShape::SingleFile),
            PathBuf::from("Plugin.asi")
        );
        let single_destination =
            install_root_destination(single, single, Path::new("C:/game"), RootShape::SingleFile);
        assert_eq!(
            single_destination
                .to_string_lossy()
                .replace('\\', "/"),
            "C:/game/Plugin.asi"
        );
    }
