    #[cfg(windows)]
    #[test]
    fn a_folder_package_keeps_the_files_it_reaches_through_a_junction()
    {
        // A mod folder whose textures sit in a junctioned folder (shared
        // between two cars, or moved to another drive) was imported without
        // them: the copy into the library and the analysis both walked past
        // the junction as neither a folder nor a file, so the car deployed
        // with no textures and nothing said so.
        let root = test_root("import_junction");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("Cars");
        let car = package.join("modloader").join("cars");
        fs::create_dir_all(&car).fixture("create fixture");
        fs::write(car.join("car.dff"), b"car").fixture("write fixture");
        let shared = root.join("shared-textures");
        fs::create_dir_all(&shared).fixture("create fixture");
        fs::write(shared.join("car.txd"), b"textures").fixture("write fixture");
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(car.join("textures"))
            .arg(&shared)
            .stdout(std::process::Stdio::null())
            .status()
            .fixture("run mklink");
        assert!(status.success(), "create the junction");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };

        let report = crate::planning::analyze_package(&package, &game_root).fixture("analyze");
        import_package_with_options(&package, &options, OptionSelection::DeclaredOnly, RootRefresh::Keep)
            .fixture("import");

        assert!(
            report.entries.iter().any(|entry| entry.path == "modloader/cars/textures/car.txd" && !entry.is_dir),
            "the analysis sees the texture"
        );
        let library = state_directory(&game_root).join("library").join("cars").join("source");
        let copied = library.join("modloader").join("cars").join("textures").join("car.txd");
        assert_eq!(fs::read(&copied).ok().as_deref(), Some(&b"textures"[..]), "the library holds the texture");
        // `remove_dir` takes the junction away without touching its target.
        fs::remove_dir(car.join("textures")).fixture("remove the junction");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
