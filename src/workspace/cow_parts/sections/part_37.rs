
    #[test]
    fn an_interrupted_build_manifest_does_not_block_a_retry()
    {
        let root = fixture();
        let deployments = deployment_directory(&root, "p");
        fs::create_dir_all(&deployments).expect("create deployments");
        // A build writes the manifest before renaming staging into place. A
        // crash in that window leaves a manifest whose root never appeared.
        fs::write(
            deployments.join("environment.json"),
            "{\"version\":1,\"partial\":true}",
        )
        .expect("write interrupted manifest");
        let report = build_environment(&root, "p").expect("build after interruption");
        assert!(Path::new(&report.environment_root).is_dir());
        let manifest = read_manifest(&root, "p")
            .expect("read manifest")
            .expect("manifest exists");
        assert_eq!(manifest.recipe_sha256, report.recipe_sha256);
        fs::remove_dir_all(&root).expect("remove fixture");
    }
