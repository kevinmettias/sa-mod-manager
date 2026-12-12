
    #[test]
    fn an_imported_bundle_never_carries_its_exporters_online_consent()
    {
        // Running a modded game online is a risk only its owner can accept.
        // The bundle carried the exporter's acceptance, so a shared profile
        // launched online with mods without its new owner ever being asked.
        let root = bundle_root("online-consent");
        write_empty_profile(&root, "portable");
        crate::workspace::set_profile_online_risk_acknowledged(&root, "portable", ProfileModActivation::Enabled)
            .fixture("acknowledge");
        let export = export_profile_bundle(&root, "portable", None).fixture("export");

        import_profile_bundle(BundleImportRequest {
        game_root: &root,
        bundle_path: Path::new(&export.path),
        name_override: Some("shared"),
        force: false,
        activate: false,
    })
            .fixture("import");
        assert!(
            !crate::workspace::is_profile_online_risk_acknowledged(&root, "shared"),
            "the importer has not accepted the risk"
        );

        // Restoring the owner's own pre-update snapshot keeps their consent.
        import_profile_bundle_keeping(
            &root,
            ProfileBundleRequest {
                bundle_path: Path::new(&export.path),
                name_override: Some("portable"),
                force: true,
                activate: false,
            },
            &BTreeSet::new(),
        )
        .fixture("restore snapshot");
        assert!(crate::workspace::is_profile_online_risk_acknowledged(&root, "portable"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
