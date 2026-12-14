    #[test]
    fn an_edit_to_a_mod_used_in_place_makes_its_environment_stale()
    {
        // A dev link or an adopted folder is used where it lies, not copied
        // into the library, so no import record changes when it is edited.
        // The inputs revision hashed only the import record, and an edited
        // dev folder left the environment current: a launch ran the code the
        // environment was built with, though a dev link promises the next run
        // picks up its edits.
        let root = fixture();
        let work = root.join("devwork").join("m");
        fs::create_dir_all(work.join("payload")).fixture("create work folder");
        fs::write(work.join("payload").join("mod.dat"), b"modded").fixture("write work file");
        let config_path = state_directory(&root).join("mods").join("m").join("mod.json");
        let config = serde_json::json!({
            "version": 1, "id": "m", "package": work.display().to_string(), "source_root": work.display().to_string(), "enabled": true,
            "install_roots": [{"source": "payload", "target": "data", "kind": "modloader", "enabled": true, "optional": false}]
        });
        fs::write(&config_path, config.to_string()).fixture("point the mod at its work folder");
        build_environment(&root, "p").fixture("build");
        assert!(!environment_status(&root, "p").fixture("status").stale, "just built");

        fs::write(work.join("payload").join("mod.dat"), b"modded again, longer").fixture("edit the work file");

        assert!(environment_status(&root, "p").fixture("status").stale, "the edit is not in the environment");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
