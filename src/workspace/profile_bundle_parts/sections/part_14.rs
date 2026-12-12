
    #[test]
    fn a_library_mod_without_its_source_is_reported_missing_not_bound_elsewhere()
    {
        // A library mod whose extracted source is gone was bound to whatever
        // its config named that still existed: its download archive, which a
        // run cannot read as a folder, or another install's library, which
        // that install's updates and removals then changed under this one.
        let root = bundle_root("missing-source");
        let archive = root.join("downloads").join("SkyGfx.zip");
        fs::create_dir_all(archive.parent().fixture("downloads")).fixture("create downloads");
        fs::write(&archive, b"zip").fixture("write archive");
        let gone = state_directory(&root).join("library").join("probe").join("source");
        let probe = round_trip_probe(&root, &archive, &gone, "from-archive");
        assert_eq!(probe.import.missing_library, vec!["probe".to_string()], "the archive");
        assert_eq!(probe.import.in_place_sources, 0);
        assert_ne!(
            probe.source_root.as_deref(),
            Some(archive.display().to_string().as_str())
        );

        let other_library = root
            .join("other-install")
            .join(".sa-mod-manager")
            .join("library")
            .join("probe")
            .join("source");
        fs::create_dir_all(&other_library).fixture("create the other install's library");
        let probe = round_trip_probe(&root, &archive, &other_library, "from-other-library");
        assert_eq!(
            probe.import.missing_library,
            vec!["probe".to_string()],
            "another install's library"
        );
        assert_eq!(probe.import.in_place_sources, 0);
        assert_ne!(
            probe.source_root.as_deref(),
            Some(other_library.display().to_string().as_str())
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
