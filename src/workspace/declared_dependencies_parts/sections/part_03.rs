
    fn fixture_root() -> PathBuf
    {
        // Nanosecond stamp: two tests in one process must not share a fixture.
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-declared-{}-{stamp}",
            std::process::id()
        ));
        if root.exists()
        {
            fs::remove_dir_all(&root).fixture("clear fixture");
        }
        fs::create_dir_all(&root).fixture("create fixture");
        return root;
    }
