
    fn write_profile_row(root: &Path, id: &str, state: ProfileRowState)
    {
        let path = state_directory(root).join("profiles").join("test.json");
        let mut profile: serde_json::Value = if path.exists()
        {
            serde_json::from_str(&fs::read_to_string(&path).fixture("read profile"))
                .fixture("parse profile")
        }
        else
        {
            serde_json::json!({
                "version": 1,
                "name": "test",
                "game_root": root.display().to_string(),
                "mods": []
            })
        };
        let mods = profile["mods"].as_array_mut().fixture("mods array");
        mods.push(serde_json::json!({
            "id": id,
            "enabled": state.is_enabled(),
            "load_order": mods.len() as i64,
            "config": state_directory(root).join("mods").join(id).join("mod.json").display().to_string(),
        }));
        write_json(&path, &profile);
    }
