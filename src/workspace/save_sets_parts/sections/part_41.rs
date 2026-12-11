
    #[test]
    fn a_bound_set_wins_over_the_default_vault()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"bound");
        write_profile(&root, "p");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).expect("create");
        set_profile_save_set(&root, "p", Some("main")).expect("bind");
        let (name, created) =
            ensure_environment_vault(&root, "p", &roots).expect("bound");
        assert_eq!(name, "main");
        assert!(!created);
        assert!(!save_set_exists(&root, &default_vault_name("p")));
        fs::remove_dir_all(&root).expect("remove fixture");
    }
