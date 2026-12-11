
    fn write_version_record(root: &Path, display: &str)
    {
        let path = state_directory(root).join("game").join("version.json");
        fs::create_dir_all(path.parent().fixture("version parent")).fixture("game dir");
        fs::write(
            &path,
            format!(
                r#"{{"version":1,"adapter":"gta-sa","variant":"sa-1.0","display":"{display}","detected_unix":1,"generation":1,"evidence":[]}}"#
            ),
        )
        .fixture("write version record");
    }
