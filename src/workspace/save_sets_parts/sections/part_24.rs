
    #[test]
    fn links_an_external_artifact_to_a_revision()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"one");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).expect("create");
        let revision = read_save_set_index(&root, "main").expect("index").revisions[0]
            .id
            .clone();
        let recording = root.join("input-recording.json");
        fs::write(&recording, br#"{"events":[]}"#).expect("recording");
        let artifact = link_save_artifact(
            &SaveRevisionTarget {
                game_root: &root,
                set: "main",
                revision_id: &revision,
            },
            &SaveArtifactLink {
                provider: "input-lab",
                format: Some("events"),
                path: &recording,            },
        )
        .expect("link");
        assert_eq!(artifact.provider, "input-lab");
        assert_eq!(artifact.format.as_deref(), Some("events"));
        assert!(artifact.sha256.starts_with("sha256:"));
        let again = link_save_artifact(
            &SaveRevisionTarget {
                game_root: &root,
                set: "main",
                revision_id: &revision,
            },
            &SaveArtifactLink {
                provider: "input-lab",
                format: Some("events"),
                path: &recording,            },
        )
        .expect("duplicate link");
        assert_eq!(again, artifact);
        let index = read_save_set_index(&root, "main").expect("index");
        assert_eq!(index.revisions[0].linked_artifacts.len(), 1);

        // Re-recording the artifact in place updates the stored hash instead of
        // returning the stale one or adding a duplicate.
        fs::write(&recording, br#"{"events":[1]}"#).expect("re-record");
        let relinked = link_save_artifact(
            &SaveRevisionTarget {
                game_root: &root,
                set: "main",
                revision_id: &revision,
            },
            &SaveArtifactLink {
                provider: "input-lab",
                format: Some("events"),
                path: &recording,            },
        )
        .expect("re-link");
        assert_ne!(relinked.sha256, artifact.sha256);
        let index = read_save_set_index(&root, "main").expect("index");
        assert_eq!(index.revisions[0].linked_artifacts.len(), 1);
        assert_eq!(index.revisions[0].linked_artifacts[0].sha256, relinked.sha256);
        let error = link_save_artifact(
            &SaveRevisionTarget {
                game_root: &root,
                set: "main",
                revision_id: &revision,
            },
            &SaveArtifactLink {
                provider: "nonsense",
                format: None,
                path: &recording,            },
        )
        .expect_err("unknown provider");
        assert!(format!("{error}").contains("unknown artifact provider"));

        assert!(
            unlink_save_artifact(
            &SaveRevisionTarget {
                game_root: &root,
                set: "main",
                revision_id: &revision,
            },
            &SaveArtifactKey {
                provider: "input-lab",
                path: &recording,
            },
        )
                .expect("unlink")
        );
        let index = read_save_set_index(&root, "main").expect("index");
        assert!(index.revisions[0].linked_artifacts.is_empty());
        assert!(recording.is_file(), "the artifact itself is kept");
        let again =
            unlink_save_artifact(
            &SaveRevisionTarget {
                game_root: &root,
                set: "main",
                revision_id: &revision,
            },
            &SaveArtifactKey {
                provider: "input-lab",
                path: &recording,
            },
        )
                .expect_err("already unlinked");
        assert!(format!("{again}").contains("has no"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }
