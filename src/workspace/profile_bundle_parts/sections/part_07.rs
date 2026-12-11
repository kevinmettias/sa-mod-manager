
    fn write_empty_profile(root: &Path, name: &str)
    {
        write_profile_json(
            root,
            &ProfileJson {
                name: name.to_string(),
                ..Default::default()
            },
        )
        .fixture("write profile");
    }
