
    #[test]
    fn first_environment_launch_inherits_live_once_then_reuses_the_vault()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"pre");
        write_profile(&root, "p");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        let (name, created) =
            ensure_environment_vault(&root, "p", &roots).fixture("vault");
        assert_eq!(name, default_vault_name("p"));
        assert!(created);
        let index = read_save_set_index(&root, &name).fixture("index");
        assert_eq!(index.revisions.len(), 1);
        assert_eq!(index.revisions[0].file_count, 1);
        let profile = read_profile_json(&state_directory(&root).join("profiles").join("p.json"))
            .fixture("profile");
        assert_eq!(profile_save_set(&profile).as_deref(), Some(name.as_str()));

        // The second launch must not inherit the changed live saves again.
        write_save(&live, "GTASAsf1.b", b"changed");
        write_save(&live, "GTASAsf2.b", b"new");
        let (again, created_again) =
            ensure_environment_vault(&root, "p", &roots).fixture("reuse");
        assert_eq!(again, name);
        assert!(!created_again);
        let index = read_save_set_index(&root, &name).fixture("index");
        assert_eq!(index.revisions.len(), 1);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
