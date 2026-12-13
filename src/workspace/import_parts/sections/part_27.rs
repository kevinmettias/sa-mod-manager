
    #[test]
    fn a_reimport_that_fails_after_the_source_swap_leaves_the_mod_as_it_was()
    {
        // The new library source was swapped in before import.json and
        // mod.json were written; a failure after the swap left new files
        // beside a new import.json and the old mod.json, so a run deployed
        // the new files by the old roots. Here the mod.json write fails.
        let root = test_root("import_atomic_swap");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("Pack");
        let payload = package.join("modloader").join("pack");
        fs::create_dir_all(&payload).fixture("create fixture");
        fs::write(payload.join("a.dff"), b"v1").fixture("write fixture");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        import_package_with_options(
            &package,
            &options,
            OptionSelection::DeclaredOnly,
            RootRefresh::Keep,
        )
        .fixture("import v1");
        let state = state_directory(&game_root);
        let library = state.join("library").join("pack");
        let manifest_v1 = fs::read(library.join("import.json")).fixture("read import.json");

        fs::write(payload.join("a.dff"), b"v2-changed").fixture("write v2");
        fs::write(payload.join("b.dff"), b"new").fixture("write v2");
        let config = state.join("mods").join("pack").join("mod.json");
        let set_read_only = |read_only: bool| {
            let mut permissions = fs::metadata(&config).fixture("stat").permissions();
            // the test toggles read-only to model a locked config, and clippy's lint targets production permission changes rather than fixture setup
            #[allow(clippy::permissions_set_readonly_false)]
            permissions.set_readonly(read_only);
            fs::set_permissions(&config, permissions).fixture("set permissions");
        };
        set_read_only(true);

        import_package_with_options(
            &package,
            &options,
            OptionSelection::DeclaredOnly,
            RootRefresh::Keep,
        )
            .expect_err("the mod.json write fails");
        set_read_only(false);

        assert_eq!(
            fs::read(library.join("source").join("modloader").join("pack").join("a.dff"))
                .fixture("read library source"),
            b"v1",
            "the previous library source is back"
        );
        assert!(!library.join("source").join("modloader").join("pack").join("b.dff").exists());
        assert_eq!(
            fs::read(library.join("import.json")).fixture("read import.json"),
            manifest_v1,
            "import.json describes the source that is in place"
        );
        remove_directory_if_exists(&root).fixture("remove fixture");
    }
