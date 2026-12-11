
    fn test_root(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        remove_test_profile(&root);
        fs::create_dir_all(&root).expect("the test fixture is created before this assertion reads it");
        return root;
    }
