    #[test]
    fn a_mod_sourced_from_the_game_folder_is_refused_even_forced()
    {
        // A mod whose source is the game folder (a dev link made before such
        // links were refused, or a hand-edited mod.json) passed preflight: a
        // run copied the whole game into the mod's target, the manager's
        // environments, library and journals included, so each run held the
        // game again. Forcing a run must not allow that either. A mod's own
        // library and a folder in the game (a mod used in place) still pass.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-game-source-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let library = state.join("library").join("lib").join("source");
        fs::create_dir_all(&library).fixture("create fixture");
        fs::write(library.join("lib.dat"), b"lib").fixture("write fixture");
        let in_place = root.join("scripts");
        fs::create_dir_all(&in_place).fixture("create fixture");
        let sources = [("whole", root.clone()), ("state", state.clone()), ("lib", library), ("local", in_place)];
        let mut members: BTreeMap<&str, serde_json::Value> = BTreeMap::new();
        for (id, source) in &sources
        {
            let config = state.join("mods").join(id).join("mod.json");
            fs::create_dir_all(state.join("mods").join(id)).fixture("create fixture");
            let document = serde_json::json!({
                "version": 1, "id": id, "package": source.display().to_string(), "source_root": source.display().to_string(), "enabled": true,
                "install_roots": [{"source": ".", "target": format!("modloader/{id}"), "kind": "modloader", "enabled": true, "optional": false}]
            });
            fs::write(&config, document.to_string()).fixture("write fixture");
            members.insert(id, serde_json::json!({"id": id, "enabled": true, "config": config.display().to_string()}));
        }
        let write_profile = |name: &str, ids: &[&str]| {
            let picked: Vec<&serde_json::Value> = ids.iter().filter_map(|id| members.get(id)).collect();
            let profile = serde_json::json!({"version": 1, "name": name, "mods": picked});
            fs::write(state.join("profiles").join(format!("{name}.json")), profile.to_string()).fixture("write fixture");
        };
        write_profile("whole", &["whole"]);
        write_profile("state", &["state"]);
        write_profile("fine", &["lib", "local"]);

        for profile in ["whole", "state"]
        {
            let refused = preflight_profile(&root, profile, ForceMode::Forced);
            let message = refused.err().map_or_else(String::new, |err| err.to_string());
            assert!(message.contains("copies from"), "{profile}: {message}");
        }
        let fine = preflight_profile(&root, "fine", ForceMode::Unforced).fixture("preflight");
        assert!(fine.blockers.is_empty(), "{:?}", fine.blockers);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
