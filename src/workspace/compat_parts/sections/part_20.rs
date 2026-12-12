
    #[test]
    fn ignore_file_rule_fires_and_fix_writes_profile_list()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-compat-fix-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let rosa_source = state
            .join("library")
            .join("rosa_evolved_june")
            .join("source");
        fs::create_dir_all(&rosa_source).fixture("create fixture");
        fs::write(rosa_source.join("weapon.dat"), b"weapon").fixture("write fixture");
        let profiles = state.join("profiles");
        fs::create_dir_all(&profiles).fixture("create fixture");
        let profile = serde_json::json!({
            "version": 1,
            "name": "p",
            "mods": [
                {"id": "immersive_weapons_pack-1", "enabled": true, "load_order": SAMPLE_LOAD_ORDER, "config": "immersive/mod.json"},
                {"id": "rosa_evolved_june", "enabled": true, "load_order": SAMPLE_SECOND_LOAD_ORDER, "config": "rosa/mod.json"}
            ]
        });
        fs::write(
            profiles.join("p.json"),
            serde_json::to_string(&profile).fixture("serialize"),
        )
        .fixture("write fixture");

        let findings = check_profile_compat(&root, "p").fixture("check");
        let finding = findings
            .iter()
            .find(|finding| finding.rule == "immersive-weapons-rosa-weapon-dat")
            .fixture("the file-ignore rule fires");
        assert!(
            finding
                .evidence
                .iter()
                .any(|line| line == "enabled: immersive_weapons_pack-1, rosa_evolved_june"),
            "the finding names the matched mods: {:?}",
            finding.evidence
        );

        let fixed = apply_compat_fixes(&root, "p").fixture("fix");
        assert_eq!(fixed.len(), 1);
        let after = read_profile_json(&profiles.join("p.json")).fixture("read profile");
        let ignored = after
            .extra
            .get("ignore_files")
            .and_then(serde_json::Value::as_array)
            .fixture("ignore_files array");
        assert!(ignored.iter().any(|value| value.as_str() == Some("weapon.dat")));
        assert!(check_profile_compat(&root, "p")
            .fixture("recheck")
            .iter()
            .all(|finding| finding.rule != "immersive-weapons-rosa-weapon-dat"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
