
    fn write_profile(root: &Path, name: &str)
    {
        let profiles = state_directory(root).join("profiles");
        fs::create_dir_all(&profiles).fixture("profiles");
        fs::write(
            profiles.join(format!("{name}.json")),
            format!(r#"{{"version":1,"name":"{name}","mods":[]}}"#),
        )
        .fixture("profile");
    }
