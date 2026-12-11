
    fn fixture() -> PathBuf
    {
        let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-save-sets-{}-{}-{}",
            std::process::id(),
            unix_now(),
            unique
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        return root;
    }
