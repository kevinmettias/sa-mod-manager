
    #[test]
    fn a_machine_state_set_cannot_be_bound_as_a_play_set()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"live");
        write_profile(&root, "p");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
        let snapshot = root.join("emulator-state");
        fs::create_dir_all(&snapshot).fixture("snapshot");
        fs::write(snapshot.join("state.bin"), b"machine").fixture("state");
        import_save_revision(ImportSaveRevision {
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
        let error = set_profile_save_set(&root, "p", Some("main"))
            .expect_err("machine state cannot be a play set");
        assert!(
            format!("{error}").contains("does not represent save files"),
            "{error}"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
