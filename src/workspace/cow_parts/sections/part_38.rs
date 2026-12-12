
    #[test]
    fn building_twice_is_refused_without_touching_the_first()
    {
        let root = fixture();
        build_environment(&root, "p").fixture("build");
        let error = build_environment(&root, "p").expect_err("second build");
        assert!(format!("{error}").contains("already exists"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
