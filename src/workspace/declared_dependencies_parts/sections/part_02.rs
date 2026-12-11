
    fn write_json(path: &Path, value: &serde_json::Value)
    {
        fs::create_dir_all(path.parent().expect("parent")).expect("create dirs");
        fs::write(
            path,
            serde_json::to_string_pretty(value).expect("serialize fixture"),
        )
        .expect("write fixture");
    }
