
    #[test]
    fn machine_state_revisions_are_import_only_and_never_restored()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"live");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).expect("create");
        let snapshot = root.join("emulator-state");
        fs::create_dir_all(&snapshot).expect("snapshot");
        fs::write(snapshot.join("state.bin"), b"machine").expect("state");
        let revision = import_save_revision(ImportSaveRevision {
            game_root: &root,
            save_set: "main",
            source_root: &snapshot,
            reason: "emulator state",
            source_label: "emulator",
            label: None,
            tags: &[],
            provider: Some("emulator"),
            format: Some("pcsx2"),
            make_active: true,
        })
        .expect("import emulator state");
        let target = root.join("target");
        fs::create_dir_all(&target).expect("target");
        fs::write(target.join("GTASAsf1.b"), b"live save").expect("live save");
        let error = materialize_revision(
            &root,
            "main",
            &revision.id,
            &[SaveRootSource {
                label: "saves",
                path: &target,
            }],
        )
        .expect_err("machine state is not a save-file restore");
        assert!(
            format!("{error}").contains("does not represent save files"),
            "{error}"
        );
        assert_eq!(
            fs::read(target.join("GTASAsf1.b")).expect("live save"),
            b"live save",
            "the save root is untouched"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }
