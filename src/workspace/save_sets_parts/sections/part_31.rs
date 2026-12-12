
    #[test]
    fn revision_labels_are_user_metadata_and_do_not_follow_branches()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"one");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
        let index = read_save_set_index(&root, "main").fixture("index");
        let revision = index.active.clone().fixture("active");
        let labelled = label_save_revision(
            &SaveRevisionTarget {
                game_root: &root,
                set: "main",
                revision_id: &revision,
            },
            &RevisionLabel {
                label: Some("Before Mission 12"),
                tags: &["mission".to_string(), "checkpoint".to_string()],
                clear: false,
            },
        )
        .fixture("label");
        assert_eq!(labelled.label.as_deref(), Some("Before Mission 12"));
        assert_eq!(labelled.tags, vec!["mission", "checkpoint"]);
        branch_save_set(BranchSaveSet {
            game_root: &root,
            from: "main",
            revision: &revision,
            new_name: "branch",
            description: None,
        })
        .fixture("branch");
        let branch = read_save_set_index(&root, "branch").fixture("branch index");
        assert!(branch.revisions[0].label.is_none());
        assert!(branch.revisions[0].tags.is_empty());
        let cleared = label_save_revision(
            &SaveRevisionTarget {
                game_root: &root,
                set: "main",
                revision_id: &revision,
            },
            &RevisionLabel {
                label: None,
                tags: &[],
                clear: true,
            },
        )
        .fixture("clear");
        assert!(cleared.label.is_none());
        assert!(cleared.tags.is_empty());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
