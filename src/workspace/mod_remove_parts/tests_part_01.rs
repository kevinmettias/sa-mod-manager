    #[test]
    fn removal_drops_profile_entries_and_directories()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-modremove-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("mods").join("probe")).fixture("create fixture");
        fs::create_dir_all(state.join("library").join("probe").join("source"))
            .fixture("create fixture");
        fs::create_dir_all(state.join("local-packages").join("probe"))
            .fixture("create fixture");
        fs::write(
            state.join("local-packages").join("probe").join("manifest.json"),
            "{}",
        )
        .fixture("create fixture");
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        let config = state.join("mods").join("probe").join("mod.json");
        fs::write(
            &config,
            r#"{"version":1,"id":"probe","package":"x","install_roots":[]}"#,
        )
        .fixture("write fixture");
        fs::write(
            state.join("profiles").join("keep.json"),
            format!(
                r#"{{"version":1,"name":"keep","game_root":"{}","mods":[{{"id":"probe","enabled":true,"load_order":100,"config":"{}"}}]}}"#,
                root.display().to_string().replace('\\', "\\\\"),
                config.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");

        let removal = remove_mod(&root, "probe", LibraryRetention::Discard).fixture("remove");
        assert_eq!(removal.profiles, vec!["keep".to_string()]);
        assert!(!state.join("mods").join("probe").exists());
        assert!(!state.join("library").join("probe").exists());
        assert!(!state.join("local-packages").join("probe").exists());
        let profile = fs::read_to_string(state.join("profiles").join("keep.json"))
            .fixture("read profile");
        assert!(!profile.contains("probe"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn removing_a_mod_keeps_each_separator_above_the_same_mod()
    {
        // A separator's position is a display slot in the profile's list.
        // Removing a mod above it moved every later mod up a slot but left
        // the separator's number alone, so it fell onto the next mod down.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-modremove-separators-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        let mut entries = Vec::new();
        for (slot, id) in ["a", "b", "c", "d"].into_iter().enumerate()
        {
            let config = state.join("mods").join(id).join("mod.json");
            fs::create_dir_all(config.parent().fixture("config dir")).fixture("create fixture");
            fs::write(
                &config,
                format!(r#"{{"version":1,"id":"{id}","package":"x","install_roots":[]}}"#),
            )
            .fixture("write fixture");
            entries.push(serde_json::json!({
                "id": id,
                "enabled": true,
                "load_order": slot * LOAD_ORDER_STEP,
                "config": config,
            }));
        }
        fs::write(
            state.join("profiles").join("keep.json"),
            serde_json::json!({"version": 1, "name": "keep", "mods": entries}).to_string(),
        )
        .fixture("write fixture");
        let separator = crate::workspace::Separator {
            id: "s1".to_string(),
            name: "Graphics".to_string(),
            position: SAMPLE_POSITION,
        };
        crate::workspace::write_separators(&state, "keep", &[separator]).fixture("write separators");

        remove_mod(&root, "a", LibraryRetention::Discard).fixture("remove");

        let separators = crate::workspace::read_separators(&state, "keep");
        let mut shown = read_profile_json(&state.join("profiles").join("keep.json"))
            .fixture("read profile")
            .mods;
        shown.sort_by(|left, right| {
            left.load_order
                .cmp(&right.load_order)
                .then_with(|| left.id.cmp(&right.id))
        });
        assert_eq!(shown[separators[0].position].id, "c", "Graphics stays above c");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }




    #[test]
    fn a_removed_mods_title_and_notes_do_not_pass_to_the_next_mod_with_its_id()
    {
        // The mod's presentation record and the owner's notes are keyed by
        // its id. Removing the mod left both behind, so the next, unrelated
        // mod imported under that id showed the old Nexus title and notes.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-modremove-meta-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let config = state.join("mods").join("probe").join("mod.json");
        fs::create_dir_all(config.parent().fixture("config dir")).fixture("create fixture");
        fs::write(
            &config,
            r#"{"version":1,"id":"probe","package":"x","install_roots":[]}"#,
        )
        .fixture("write fixture");
        let mut records = BTreeMap::new();
        for id in a_removed_mods_title_and_notes_do_not_pass_to_the_next_mod_with_its_id_cases()
        {
            records.insert(
                id.to_string(),
                ModDisplayRecord {
                    title: Some(format!("{id} from Nexus")),
                    source_kind: "nexus".to_string(),
                    ..Default::default()
                },
            );
        }
        crate::workspace::write_display_meta(&state, &records).fixture("write display records");
        let mut meta = BTreeMap::new();
        for id in a_removed_mods_title_and_notes_do_not_pass_to_the_next_mod_with_its_id_cases_2()
        {
            meta.insert(
                id.to_string(),
                crate::workspace::ModMeta {
                    note: format!("notes on {id}"),
                    ..Default::default()
                },
            );
        }
        crate::workspace::write_mod_meta(&state, &meta).fixture("write mod notes");

        let removal = remove_mod(&root, "probe", LibraryRetention::Discard).fixture("remove");

        let records = crate::workspace::read_display_meta(&state);
        let meta = crate::workspace::read_mod_meta(&state);
        assert!(!records.contains_key("probe"), "the removed mod's title is gone");
        assert!(!meta.contains_key("probe"), "the removed mod's notes are gone");
        assert!(records.contains_key("other"), "other mods keep their titles");
        assert!(meta.contains_key("other"), "other mods keep their notes");
        let kept_in_trash = removal.trash_batches.iter().any(|batch| {
            return collect_files_recursive(batch).is_ok_and(|files| {
                files.iter().any(|file| {
                    fs::read_to_string(file).is_ok_and(|text| text.contains("probe from Nexus"))
                })
            });
        });
        assert!(kept_in_trash, "the removed records stay recoverable from the trash");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }



    /// Cases for `a_removed_mods_title_and_notes_do_not_pass_to_the_next_mod_with_its_id`, declared apart from the logic that reads them.
    fn a_removed_mods_title_and_notes_do_not_pass_to_the_next_mod_with_its_id_cases() -> Vec<&'static str>
    {
        return vec!["probe", "other"];
    }

    /// Cases for `a_removed_mods_title_and_notes_do_not_pass_to_the_next_mod_with_its_id`, declared apart from the logic that reads them.
    fn a_removed_mods_title_and_notes_do_not_pass_to_the_next_mod_with_its_id_cases_2() -> Vec<&'static str>
    {
        return vec!["probe", "other"];
    }

    #[test]
    fn a_removed_mods_update_result_does_not_pass_to_the_next_mod_with_its_id()
    {
        // The cached update result is keyed by the mod's id, like its title
        // and notes. Removing the mod left it, so the next, unrelated mod
        // imported under that id showed the old mod's "update available",
        // with its version and download, until its own check ran.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-modremove-update-cache-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let config = state.join("mods").join("probe").join("mod.json");
        fs::create_dir_all(config.parent().fixture("config dir")).fixture("create fixture");
        fs::write(&config, r#"{"version":1,"id":"probe","package":"x","install_roots":[]}"#)
            .fixture("write fixture");
        let other = state.join("mods").join("other").join("mod.json");
        fs::create_dir_all(other.parent().fixture("config dir")).fixture("create fixture");
        fs::write(&other, r#"{"version":1,"id":"other","package":"y","install_roots":[]}"#)
            .fixture("write fixture");
        let cache = state.join("update").join("cache");
        fs::create_dir_all(&cache).fixture("create fixture");
        for id in a_removed_mods_update_result_does_not_pass_to_the_next_mod_with_its_id_cases()
        {
            fs::write(
                cache.join(format!("{id}.json")),
                serde_json::json!({
                    "version": 1,
                    "checked_unix": 1,
                    "item": {
                        "mod_id": id,
                        "latest_version": "2.0",
                        "scheme": "semver",
                        "relation": "newer",
                        "status": "update-available",
                        "source_kind": "github",
                        "checked_unix": 1
                    }
                })
                .to_string(),
            )
            .fixture("write cached result");
        }
        assert!(crate::workspace::read_update_cache(&root).contains_key("probe"), "fixture is cached");

        remove_mod(&root, "probe", LibraryRetention::Discard).fixture("remove");

        let cached = crate::workspace::read_update_cache(&root);
        assert!(!cached.contains_key("probe"), "the removed mod's update result is gone");
        assert!(cached.contains_key("other"), "other mods keep theirs");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    /// Cases for `a_removed_mods_update_result_does_not_pass_to_the_next_mod_with_its_id`, declared apart from the logic that reads them.
    fn a_removed_mods_update_result_does_not_pass_to_the_next_mod_with_its_id_cases() -> Vec<&'static str>
    {
        return vec!["probe", "other"];
    }