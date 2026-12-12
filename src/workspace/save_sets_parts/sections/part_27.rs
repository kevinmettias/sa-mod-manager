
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
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
        let snapshot = root.join("emulator-state");
        fs::create_dir_all(&snapshot).fixture("snapshot");
        fs::write(snapshot.join("state.bin"), b"machine").fixture("state");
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
        .fixture("import emulator state");
        let target = root.join("target");
        fs::create_dir_all(&target).fixture("target");
        fs::write(target.join("GTASAsf1.b"), b"live save").fixture("live save");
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
            fs::read(target.join("GTASAsf1.b")).fixture("live save"),
            b"live save",
            "the save root is untouched"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
