
    #[test]
    fn a_failed_build_staging_tree_is_removed()
    {
        let root = fixture();
        let staging = deployment_directory(&root, "p").join(".building-test");
        fs::create_dir_all(&staging).fixture("staging");
        fs::write(staging.join("partial.bin"), b"partial").fixture("partial");
        {
            let _cleanup = StagingCleanup {
                path: staging.clone(),
                armed: true,
            };
        }
        assert!(!staging.exists(), "an armed guard removes the partial tree");

        fs::create_dir_all(&staging).fixture("staging again");
        {
            let mut cleanup = StagingCleanup {
                path: staging.clone(),
                armed: true,
            };
            cleanup.armed = false;
        }
        assert!(staging.exists(), "a successful build keeps its moved tree");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
