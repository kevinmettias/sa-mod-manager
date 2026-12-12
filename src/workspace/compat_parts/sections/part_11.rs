
    #[test]
    fn preferring_a_pair_moves_the_loser_after_the_winner()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-prefer-pair-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).fixture("create fixture");
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).fixture("create profiles");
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
            serde_json::to_string_pretty(&profile).fixture("serialize profile"),
        )
        .fixture("write profile");

        // a currently wins; preferring b moves b after a.
        prefer_conflict_copy(&root, "p", "a", "b").fixture("prefer the losing copy");
        let written: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&profile_path).fixture("read profile"))
                .fixture("parse profile");
        let mods = written["mods"].as_array().fixture("mods");
        let a_order = mods
            .iter()
            .find(|entry| entry["id"] == "a")
            .fixture("a entry")["load_order"]
            .as_i64()
            .fixture("a order");
        let b_order = mods
            .iter()
            .find(|entry| entry["id"] == "b")
            .fixture("b entry")["load_order"]
            .as_i64()
            .fixture("b order");
        assert!(b_order > a_order, "b must load after a: {written}");
        let rules = written["load_order_rules"].as_array().fixture("rules");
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
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
