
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
        let preference = prefer_conflict_copy(&root, "p", "a", "b").fixture("prefer the losing copy");
        assert_eq!(preference, ConflictPreference::Moved, "b changed hands");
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

    #[test]
    fn a_pair_is_preferred_whatever_case_its_ids_are_typed_in()
    {
        // Every other command takes `ZZONE` for the mod `zzone`; this one
        // compared ids exactly and refused with "profile has no mod `ZZTWO`".
        // The rule it stores names the profile's own ids, as a solve matches.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-prefer-pair-case-{}-{}",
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
                {"id": "bb", "enabled": true, "load_order": 0, "config": "bb.json"},
                {"id": "aa", "enabled": true, "load_order": 1, "config": "aa.json"},
            ]
        });
        let profile_path = profiles.join("p.json");
        fs::write(&profile_path, profile.to_string()).fixture("write profile");

        prefer_conflict_copy(&root, "p", "AA", "BB").fixture("prefer by any spelling");

        let written = load_profile_for_edit(&root, "p").fixture("read profile");
        let order: Vec<&str> = {
            let mut mods: Vec<&ProfileModEntry> = written.mods.iter().collect();
            mods.sort_by_key(|entry| entry.load_order);
            mods.iter().map(|entry| entry.id.as_str()).collect()
        };
        assert_eq!(order, vec!["aa", "bb"], "bb loads after aa");
        let rules: Vec<(&str, &str)> = written
            .load_order_rules
            .iter()
            .map(|rule| (rule.before.as_str(), rule.after.as_str()))
            .collect();
        assert_eq!(rules, vec![("aa", "bb")], "the rule names the profile's ids");
        assert!(
            prefer_conflict_copy(&root, "p", "aa", "AA").is_err(),
            "two spellings of one mod are not a pair"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
