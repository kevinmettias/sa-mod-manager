
    #[test]
    fn save_profile_record_and_reconstruction_are_labelled_inference()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-reconstruct-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let provenance = state_directory(&root).join("provenance");
        fs::create_dir_all(&provenance).fixture("create fixture");
        let archives = root.join("mods");
        fs::create_dir_all(&archives).fixture("create fixture");
        fs::write(archives.join("old.zip"), b"zip").fixture("write fixture");
        let now = unix_now();
        fs::write(
            provenance.join("saves.jsonl"),
            format!(
                "{{\"version\":1,\"save\":\"GTASAsf2.b\",\"mtime_unix\":{now},\"profile\":\"save-era\",\"journal\":\"run-x.journal\",\"snapshot\":null}}\n"
            ),
        )
        .fixture("write fixture");

        let record = profile_for_save(&root, "GTASAsf2.b").fixture("record matches");
        assert_eq!(record.profile, "save-era");

        let reconstruction = reconstruct_save(&root, "GTASAsf2.b", std::slice::from_ref(&archives))
            .fixture("reconstruct");
        assert!(reconstruction.inference);
        assert_eq!(reconstruction.save_mtime_unix, now);
        assert!(
            reconstruction
                .candidates
                .iter()
                .any(|candidate| candidate.archive.ends_with("old.zip"))
        );
        assert!(
            reconstruction
                .candidates
                .iter()
                .all(|candidate| candidate.confidence == "high")
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
