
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
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
        set_profile_save_set(&root, "p", Some("main")).fixture("bind");
        let (name, created) =
            ensure_environment_vault(&root, "p", &roots).fixture("bound");
        assert_eq!(name, "main");
        assert!(!created);
        assert!(!is_save_set_present(&root, &default_vault_name("p")));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
