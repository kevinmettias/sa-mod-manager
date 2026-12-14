    #[test]
    fn a_deploy_is_still_evidence_after_a_launch_setting_changes()
    {
        // The deploy's revision hashed the profile file whole, so binding a
        // save vault or editing the launch arguments after a deploy read as
        // "profile changed since", though neither changes what deploys.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gate-launch-setting-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write profile");
        record_deploy_event(&root, "prepared", "p", Path::new("a.journal")).fixture("record prepared");
        record_deploy_event(&root, "rolled-back", "", Path::new("a.journal")).fixture("record rollback");
        profile.launch_args = vec!["-windowed".to_string()];
        profile.extra.insert("save_set".to_string(), serde_json::json!("vault-p"));
        write_profile_json(&root, &profile).fixture("write launch settings");

        let report = collect_completion_gate(&root, "p").fixture("gate");

        let deploy = report.items.iter().find(|item| item.id == "deploy").fixture("deploy item");
        assert_eq!(deploy.status, GateStatus::Ok, "{}", deploy.detail);
        assert!(deploy.detail.contains("current profile revision"), "{}", deploy.detail);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
