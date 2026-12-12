
    #[test]
    fn a_failed_rebuild_never_costs_the_previous_environment()
    {
        // A rebuild trashes the deployment folder before building. A failed
        // build left an empty deployment folder; the next rebuild trashed that
        // as a newer "environment" batch and pruning (keep 1) then deleted
        // the real previous environment, game-written files included.
        let root = fixture();
        build_environment(&root, "p").fixture("build");
        let profile = state_directory(&root).join("profiles").join("p.json");
        let saved = fs::read(&profile).fixture("read profile");
        fs::remove_file(&profile).fixture("make the rebuild fail");
        let _ = rebuild_environment(&root, "p");
        // What a build that fails after creating its folder leaves behind.
        let deployment_directory_value_2 = deployment_directory(&root, "p");
        fs::create_dir_all(deployment_directory_value_2).fixture("leftover folder");
        fs::write(&profile, saved).fixture("restore the profile");

        rebuild_environment(&root, "p").fixture("rebuild");

        let trash = state_directory(&root).join("trash");
        let kept = collect_files_recursive(&trash)
            .unwrap_or_default()
            .iter()
            .any(|file| file.file_name().is_some_and(|name| name == "environment.json"));
        assert!(kept, "the previous environment is still restorable from trash");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
