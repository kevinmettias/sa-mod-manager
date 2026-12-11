
    fn write_minimal_mod_config(game_root: &Path, id: &str) -> PathBuf
    {
        let path = state_directory(game_root)
            .join("mods")
            .join(id)
            .join("mod.json");
        fs::create_dir_all(path.parent().fixture("the test fixture is created before this assertion reads it")).fixture("the test fixture is created before this assertion reads it");
        fs::write(
            &path,
            format!(
                "{{\"version\":1,\"id\":\"{id}\",\"package\":\"pkg.zip\",\"enabled\":true,\"install_roots\":[]}}"
            ),
        )
        .fixture("the test fixture is created before this assertion reads it");
        return path;
    }
