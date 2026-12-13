    /// The refused zip entries: one ordinary name and one device name.
    const SAMPLE_REFUSED_IMPORT_FILES: [(&str, &[u8]); 2] =
        [("refused.asi", b"asi"), ("NUL.ini", b"device")];

    #[test]
    fn a_refused_first_import_leaves_no_library_folder()
    {
        // An import creates `library/<id>` before it extracts into it. When the
        // archive was refused (an unsafe entry, a broken file) the empty folder
        // stayed, and doctor reported a library folder with no manifest for a
        // mod that never existed.
        use std::io::Write;
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, bytes) in SAMPLE_REFUSED_IMPORT_FILES
        {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .fixture("start entry");
            zip.write_all(bytes).fixture("write entry");
        }
        let root = test_root("refused_first_import");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("refused.zip");
        fs::write(&package, zip.finish().fixture("finish zip").into_inner()).fixture("write package");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };

        let refused = import_package_with_options(&package, &options, OptionSelection::DeclaredOnly, RootRefresh::Keep);

        assert!(refused.is_err(), "the unsafe archive is refused");
        let library = state_directory(&game_root).join("library").join("refused");
        assert!(!library.exists(), "no library folder is left for a mod that was never imported");
        remove_directory_if_exists(&root).fixture("remove fixture");
    }
