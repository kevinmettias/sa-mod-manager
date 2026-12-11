
    #[test]
    fn branches_a_revision_and_reports_external_differences()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"one");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).expect("create");
        let index = read_save_set_index(&root, "main").expect("index");
        let revision = index.active.clone().expect("active");
        branch_save_set(BranchSaveSet {
            game_root: &root,
            from: "main",
            revision: &revision,
            new_name: "branch",
            description: None,
        })
        .expect("branch");
        let branch = read_save_set_index(&root, "branch").expect("branch index");
        assert_eq!(branch.revisions.len(), 1);
        assert_eq!(branch.revisions[0].source, "branch");
        assert_eq!(branch.revisions[0].parent.as_deref(), Some(revision.as_str()));

        write_save(&live, "GTASAsf1.b", b"changed-outside");
        write_save(&live, "GTASAsf9.b", b"new-outside");
        let expected = index.last_live.expect("last live");
        let actual = manifest_for_roots(&roots).expect("actual");
        let differences = manifest_differences(&expected, &actual);
        assert!(differences.iter().any(|line| line.contains("changed outside")));
        assert!(differences.iter().any(|line| line.contains("added outside")));
        fs::remove_dir_all(&root).expect("remove fixture");
    }
