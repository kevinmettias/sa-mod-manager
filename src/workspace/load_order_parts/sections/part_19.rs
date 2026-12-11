
    fn export_entry(id: &str, activation: ProfileModActivation, load_order: i32) -> ProfileModEntry
    {
        return ProfileModEntry {
            id: id.to_string(),
            enabled: activation.is_enabled(),
            load_order,
            config: PathBuf::from(format!("{id}.json")),
            ..Default::default()
        };
    }
