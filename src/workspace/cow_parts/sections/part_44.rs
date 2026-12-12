
    #[test]
    fn an_interrupted_build_is_not_an_environment()
    {
        // A build writes its manifest, then renames staging into place. When
        // the rename failed (a scanner holding a new exe), the manifest stayed:
        // status read it as a built environment, so Play never rebuilt it, and
        // the next rebuild trashed it as the newest environment, so pruning
        // deleted the real previous one with the files the game wrote there.
        let root = fixture();
        build_environment(&root, "p").fixture("build");
        fs::write(environment_root(&root, "p").join("written-by-game.txt"), b"keep")
            .fixture("game writes into the environment");
        let manifest_path_value_2 = manifest_path(&root, "p");
        let manifest = fs::read(manifest_path_value_2).fixture("read manifest");
        let profile = state_directory(&root).join("profiles").join("p.json");
        let saved = fs::read(&profile).fixture("read profile");
        fs::remove_file(&profile).fixture("make the rebuild fail");
        let _ = rebuild_environment(&root, "p");
        // What a build interrupted between its manifest and its rename leaves.
        let deployment_directory_value = deployment_directory(&root, "p");
        fs::create_dir_all(deployment_directory_value).fixture("leftover folder");
        let manifest_path_value = manifest_path(&root, "p");
        fs::write(manifest_path_value, manifest).fixture("leftover manifest");
        fs::write(&profile, saved).fixture("restore the profile");

        assert!(
            !environment_status(&root, "p").fixture("status").built,
            "a manifest without its root is not a built environment"
        );
        rebuild_environment(&root, "p").fixture("rebuild");

        let trash = state_directory(&root).join("trash");
        let kept = collect_files_recursive(&trash)
            .unwrap_or_default()
            .iter()
            .any(|file| file.file_name().is_some_and(|name| name == "written-by-game.txt"));
        assert!(kept, "the previous environment is still restorable from trash");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
