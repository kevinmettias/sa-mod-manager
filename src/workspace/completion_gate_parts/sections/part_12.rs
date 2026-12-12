use crate::prelude::FixtureValue;

    #[test]
    fn online_with_mods_is_attention_until_acknowledged()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gate-online-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        fs::write(root.join("GTA5.exe"), b"exe").fixture("write exe");
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile.mods.push(ProfileModEntry {
            id: "m".to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: root.join("missing-mod.json"),
            root_overrides: BTreeMap::new(),
        });
        write_profile_json(&root, &profile).fixture("write profile");
        crate::prelude::set_profile_online_policy(
            &root,
            "p",
            crate::prelude::OnlinePolicy::Online,
        )
        .fixture("set online");
        let mut items = Vec::new();
        collect_online_item(&root, "p", &mut items).fixture("collect");
        assert_eq!(items[0].status, GateStatus::Attention);
        assert!(items[0].detail.contains("not acknowledged"));
        crate::prelude::set_profile_online_risk_acknowledged(&root, "p", ProfileModActivation::Enabled)
            .fixture("acknowledge");
        let mut items = Vec::new();
        collect_online_item(&root, "p", &mut items).fixture("collect");
        assert_eq!(items[0].status, GateStatus::Ok);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
