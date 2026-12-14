    #[test]
    fn a_mod_whose_whole_library_source_is_gone_blocks_the_run()
    {
        // A library source that lost files blocks a run ("re-import the
        // package"), but only while the mod's import record survives. With the
        // whole library folder gone (deleted, or a profile bundle imported on
        // another machine) preflight only warned per root, and the run
        // reported success having deployed nothing of the mod. A source kept
        // in place outside the library (a dev link, an adopted folder) still
        // only warns.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-library-gone-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let write_mod = |id: &str, source: &Path| {
            let config = state.join("mods").join(id).join("mod.json");
            fs::create_dir_all(state.join("mods").join(id)).fixture("create fixture");
            fs::write(
                &config,
                serde_json::json!({
                    "version": 1, "id": id, "package": "x",
                    "source_root": source.display().to_string(), "enabled": true,
                    "install_roots": [{"source": ".", "target": "CLEO", "kind": "cleo", "enabled": true, "optional": false}]
                })
                .to_string(),
            )
            .fixture("write fixture");
            return config;
        };
        let library = write_mod("shared", &state.join("library").join("shared").join("source"));
        let in_place = write_mod("devlink", &root.join("work").join("devlink"));
        fs::write(
            state.join("profiles").join("p.json"),
            serde_json::json!({
                "version": 1, "name": "p",
                "mods": [
                    // literal: allow: the fixture value is the specimen under judgment
                    {"id": "shared", "enabled": true, "load_order": 100, "config": library.display().to_string()},
                    // literal: allow: the fixture value is the specimen under judgment
                    {"id": "devlink", "enabled": true, "load_order": 200, "config": in_place.display().to_string()}
                ]
            })
            .to_string(),
        )
        .fixture("write fixture");

        let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");

        assert!(
            outcome.blockers.iter().any(|line| line.starts_with("shared library source is missing") && line.contains("re-import")),
            "the missing library source blocks the run: {:?}",
            outcome.blockers
        );
        assert!(
            !outcome.blockers.iter().any(|line| line.contains("devlink")),
            "a missing in-place source only warns: {:?}",
            outcome.blockers
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
