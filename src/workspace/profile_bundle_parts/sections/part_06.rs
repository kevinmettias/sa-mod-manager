
    fn bundle_root(name: &str) -> PathBuf
    {
        return env::temp_dir().join(format!(
            "sa-mod-manager-profile-bundle-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
    }
