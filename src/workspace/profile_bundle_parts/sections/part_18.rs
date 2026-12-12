    #[test]
    fn a_shared_bundle_does_not_carry_its_exporters_save_folders()
    {
        // A profile's save policy can name the folder its saves are read from
        // and the folder its snapshots go to: paths on the exporter's
        // machine. A shared bundle carried both, so the importer's runs
        // snapshotted the exporter's save folder, not their own (which went
        // without a backup), and wrote snapshots wherever the exporter kept
        // theirs.
        const SAVE_RETENTION: usize = 3;
        let root = bundle_root("shared-save-folders");
        write_empty_profile(&root, "portable");
        let exporter = root.join("exporter");
        crate::workspace::set_profile_save_policy(
            &root,
            "portable",
            &crate::workspace::SavePolicyOverrides {
                mode: Some(SaveBackupMode::Snapshot),
                save_root: Some(exporter.join("GTA San Andreas User Files")),
                backup_dir: Some(exporter.join("save backups")),
                retention: Some(SAVE_RETENTION),
            },
        )
        .fixture("set the save policy");
        let export = export_profile_bundle(&root, "portable", None).fixture("export");
        let saved_policy = |name: &str| {
            let path = state_directory(&root).join("profiles").join(format!("{name}.json"));
            let profile = read_profile_json(&path).fixture("read the profile");
            return profile.extra.get("save_policy").cloned().unwrap_or_default();
        };

        let imported = import_profile_bundle(BundleImportRequest {
            game_root: &root,
            bundle_path: Path::new(&export.path),
            name_override: Some("shared"),
            force: false,
            activate: false,
        })
        .fixture("import");
        // literal: allow: the fixture value is the specimen under judgment
        assert_eq!(imported.dropped_save_folders.len(), 2, "the import names what it dropped");

        let shared = saved_policy("shared");
        assert!(shared.get("save_root").is_none(), "the exporter's save folder stays theirs: {shared}");
        assert!(shared.get("backup_dir").is_none(), "the exporter's snapshot folder stays theirs: {shared}");
        assert_eq!(shared.get("mode").and_then(serde_json::Value::as_str), Some("snapshot"), "{shared}");
        assert_eq!(
            shared.get("retention").and_then(serde_json::Value::as_u64),
            u64::try_from(SAVE_RETENTION).ok(),
            "{shared}"
        );

        // Restoring the owner's own snapshot keeps their own folders.
        import_profile_bundle_keeping(
            &root,
            ProfileBundleRequest {
                bundle_path: Path::new(&export.path),
                name_override: Some("restored"),
                force: false,
                activate: false,
            },
            &BTreeSet::new(),
        )
        .fixture("restore snapshot");
        let restored = saved_policy("restored");
        assert!(restored.get("save_root").is_some(), "{restored}");
        assert!(restored.get("backup_dir").is_some(), "{restored}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
