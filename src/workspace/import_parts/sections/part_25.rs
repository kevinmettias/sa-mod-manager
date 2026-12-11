
    fn test_root(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&root)
            .fixture("the test fixture is created before this assertion reads it");
        return root;
    }
