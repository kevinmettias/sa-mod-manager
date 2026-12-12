
    #[test]
    fn a_base_modloader_folder_in_another_case_is_still_left_out()
    {
        // An environment leaves out the base install's ModLoader mod folders,
        // supplying only the profile's. The check matched `modloader` exactly,
        // so an install whose folder is `ModLoader` leaked every base mod
        // folder into the environment, where ModLoader loaded them.
        let root = fixture();
        fs::rename(root.join("modloader"), root.join("modloader-renaming")).fixture("rename");
        fs::rename(root.join("modloader-renaming"), root.join("ModLoader")).fixture("rename");
        fs::create_dir_all(root.join("ModLoader").join("stray")).fixture("create base mod");
        fs::write(root.join("ModLoader").join("stray").join("a.dff"), b"a").fixture("write base mod");

        build_environment(&root, "p").fixture("build");

        let environment = environment_root(&root, "p");
        assert!(
            !environment.join("ModLoader").join("stray").join("a.dff").exists(),
            "the base mod folder is left out"
        );
        assert!(
            environment.join("ModLoader").join("modloader.ini").is_file(),
            "the ini directly under it is kept"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
