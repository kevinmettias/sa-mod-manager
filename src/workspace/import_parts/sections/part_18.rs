
    #[test]
    fn a_live_folder_named_by_another_spelling_of_its_path_is_still_refused()
    {
        // The guard compared path text. Run from the game folder,
        // `import modloader\MyMod` (or a path through `..`) named the adopted
        // folder differently, passed, and copied it into the library as a
        // second mod deploying over the same folder.
        let stamp = format!("{}-{}", std::process::id(), unix_now());
        let relative_root = PathBuf::from("target").join(format!("live-guard-{stamp}"));
        let game_root = std::path::absolute(&relative_root).expect("absolute game root");
        let live = game_root.join("modloader").join("MyMod");
        fs::create_dir_all(&live).expect("create live folder");
        fs::write(live.join("a.dff"), b"x").expect("write live folder");
        let config_dir = state_directory(&game_root).join("mods").join("local_mymod");
        fs::create_dir_all(&config_dir).expect("create config dir");
        fs::write(
            config_dir.join("mod.json"),
            serde_json::json!({"version": 1, "id": "local_mymod", "package": live, "source_root": live})
                .to_string(),
        )
        .expect("write config");

        for package in live_package_spellings(&game_root, &relative_root)
        {
            assert!(
                crate::workspace::live_package::refuse_live_reimport(&game_root, &package, "mymod")
                    .is_err(),
                "{} is the adopted folder",
                package.display()
            );
        }
        fs::remove_dir_all(&game_root).expect("remove fixture");
    }

    /// Every spelling of the adopted folder: relative, and through `..`.
    fn live_package_spellings(game_root: &Path, relative_root: &Path) -> Vec<PathBuf>
    {
        return vec![
            relative_root.join("modloader").join("MyMod"),
            game_root.join("modloader").join("Other").join("..").join("MyMod"),
        ];
    }
