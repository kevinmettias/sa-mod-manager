
    fn write_json(path: &Path, value: &serde_json::Value)
    {
        fs::create_dir_all(path.parent().fixture("parent")).fixture("create dirs");
        fs::write(
            path,
            serde_json::to_string_pretty(value).fixture("serialize fixture"),
        )
        .fixture("write fixture");
    }
