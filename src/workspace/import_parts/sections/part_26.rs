
    #[test]
    fn a_different_package_with_the_same_safe_id_does_not_replace_the_first()
    {
        // Fully non-ASCII names sanitize to the same id (`unnamed`); a second,
        // different mod must not be imported over the first as its "update".
        let root = test_root("import_id_collision");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).expect("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let cars = root.join("Машины");
        fs::create_dir_all(cars.join("modloader").join("cars")).expect("create fixture");
        fs::write(cars.join("modloader").join("cars").join("car.dff"), b"car").expect("write fixture");
        let guns = root.join("Оружие");
        fs::create_dir_all(guns.join("modloader").join("guns")).expect("create fixture");
        fs::write(guns.join("modloader").join("guns").join("gun.dff"), b"gun").expect("write fixture");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };

        import_package_with_options(
            &cars,
            &options,
            OptionSelection::DeclaredOnly,
            RootRefresh::Keep,
        )
        .expect("import the first mod");
        let error = import_package_with_options(
            &guns,
            &options,
            OptionSelection::DeclaredOnly,
            RootRefresh::Keep,
        )
            .expect_err("a different package must not take over the first mod's id");
        // The way out is the import command's own flag: `--as` is no flag of
        // it, so following the refusal's advice failed with "unexpected
        // argument".
        assert!(
            error.to_string().contains("--as-id <id>") && error.to_string().contains("--as-id unnamed"),
            "the refusal names the way out: {error}"
        );

        let library = state_directory(&game_root).join("library").join("unnamed").join("source");
        assert!(
            library.join("modloader").join("cars").join("car.dff").is_file(),
            "the first mod's library source is untouched"
        );
        assert!(!library.join("modloader").join("guns").exists());

        // Re-importing the same package is still an update of that mod.
        import_package_with_options(
            &cars,
            &options,
            OptionSelection::DeclaredOnly,
            RootRefresh::Keep,
        )
        .expect("re-import the first mod");
        remove_directory_if_exists(&root).expect("remove fixture");
    }
