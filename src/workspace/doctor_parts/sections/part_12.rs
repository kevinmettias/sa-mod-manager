
    #[test]
    fn doctor_names_stale_and_hardlinked_environments()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-environment-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile.extra.insert(
            "deployment".to_string(),
            serde_json::json!("environment"),
        );
        write_profile_json(&root, &profile).fixture("write profile");
        let deployments = state.join("deployments").join("p");
        // A built environment has its root; a manifest alone is a build that
        // never finished.
        fs::create_dir_all(deployments.join("root")).fixture("deployments");
        fs::write(
            deployments.join("environment.json"),
            serde_json::json!({
                "version": 1,
                "profile": "p",
                "install_root": root.display().to_string(),
                "environment_root": root.join("env").display().to_string(),
                "created_unix": 0,
                "write_isolated": false,
                "recipe_sha256": "sha256:test",
                "base": [],
                "overlay": [],
                "stats": {"linked_base_files": 1},
            })
            .to_string(),
        )
        .fixture("manifest");
        let mut findings = Vec::new();
        collect_environment_deployment_findings(&root, "p", &mut findings);
        let ids: Vec<&str> = findings.iter().map(|finding| finding.id.as_str()).collect();
        assert!(ids.contains(&"environment.stale"), "{ids:?}");
        assert!(ids.contains(&"environment.hardlinked"), "{ids:?}");

        fs::remove_file(deployments.join("environment.json")).fixture("remove manifest");
        let mut findings = Vec::new();
        collect_environment_deployment_findings(&root, "p", &mut findings);
        assert_eq!(findings[0].id, "environment.missing");
        remove_fixture(&root);
    }
