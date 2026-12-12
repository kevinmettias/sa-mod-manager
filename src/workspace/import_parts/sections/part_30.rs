
    #[test]
    fn all_options_reaches_the_options_of_an_archive_inside_the_package()
    {
        // outer.zip holds only inner.zip. `--all-options` collected the
        // options of the outer archive (none); after extraction the package
        // was re-analysed, but the inner archive's Optional/ was planned
        // without being included, so --all-options left it out.
        use std::io::Write;
        let zip_bytes = |entries: &[(&str, &[u8])]| -> Vec<u8> {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
            for (name, bytes) in entries
            {
                zip.start_file(*name, zip::write::SimpleFileOptions::default())
                    .fixture("start entry");
                zip.write_all(bytes).fixture("write entry");
            }
            return zip.finish().fixture("finish zip").into_inner();
        };
        let root = test_root("all_options_nested");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let inner = zip_bytes(&[
            ("CLEO/main.cs", b"main"),
            ("Optional/CLEO/extra.cs", b"extra"),
        ]);
        let package = root.join("outer.zip");
        fs::write(&package, zip_bytes(&[("inner.zip", &inner)])).fixture("write package");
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
            OptionSelection::IncludeAll,
            RootRefresh::Keep,
        )
        .fixture("import");

        let config = read_mod_config_json(
            &state_directory(&game_root).join("mods").join("outer").join("mod.json"),
        )
        .fixture("read config");
        assert!(
            config
                .included_options
                .iter()
                .any(|option| option.to_ascii_lowercase().contains("optional")),
            "included: {:?}, available: {:?}",
            config.included_options,
            config.available_options
        );
        remove_directory_if_exists(&root).fixture("remove fixture");
    }
