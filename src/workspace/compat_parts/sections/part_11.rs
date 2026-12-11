
    #[test]
    fn preferring_a_pair_moves_the_loser_after_the_winner()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-prefer-pair-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).expect("create fixture");
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).expect("create profiles");
        let profile = serde_json::json!({
            "version": 1,
            "name": "p",
            "mods": [
                {"id": "b", "enabled": true, "load_order": 0, "config": "b.json"},
                {"id": "a", "enabled": true, "load_order": 1, "config": "a.json"},
            ]
        });
        let profile_path = profiles.join("p.json");
        fs::write(
            &profile_path,
            serde_json::to_string_pretty(&profile).expect("serialize profile"),
        )
        .expect("write profile");

        // a currently wins; preferring b moves b after a.
        prefer_conflict_copy(&root, "p", "a", "b").expect("prefer the losing copy");
        let written: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&profile_path).expect("read profile"))
                .expect("parse profile");
        let mods = written["mods"].as_array().expect("mods");
        let a_order = mods
            .iter()
            .find(|entry| entry["id"] == "a")
            .expect("a entry")["load_order"]
            .as_i64()
            .expect("a order");
        let b_order = mods
            .iter()
            .find(|entry| entry["id"] == "b")
            .expect("b entry")["load_order"]
            .as_i64()
            .expect("b order");
        assert!(b_order > a_order, "b must load after a: {written}");
        let rules = written["load_order_rules"].as_array().expect("rules");
        assert!(
            rules
                .iter()
                .any(|rule| rule["before"] == "a" && rule["after"] == "b"),
            "the preference is stored as a profile rule: {written}"
        );

        let missing = prefer_conflict_copy(&root, "p", "a", "absent")
            .expect_err("unknown loser refused")
            .to_string();
        assert!(missing.contains("absent"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }
