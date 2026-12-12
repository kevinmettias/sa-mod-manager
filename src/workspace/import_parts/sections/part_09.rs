
    fn fixture_entry(path: &str) -> PackageEntry
    {
        return PackageEntry {
            path: path.to_string(),
            size: 1,
            is_dir: false,
        };
    }
