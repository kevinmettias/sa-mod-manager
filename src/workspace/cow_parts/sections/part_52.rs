    #[test]
    fn a_launch_setting_does_not_make_the_environment_stale()
    {
        // Staleness hashed the profile file whole, so a setting only a launch
        // reads made a built environment stale: the save vault the first
        // environment launch binds to the profile was written, and that
        // launch then refused its own environment ("the profile changed since
        // it was built"). Launch arguments, the display title and the online
        // policy did the same. What a deployment reads still does.
        let root = fixture();
        build_environment(&root, "p").fixture("build");
        let path = state_directory(&root).join("profiles").join("p.json");
        let mut profile = read_profile_json(&path).fixture("read profile");
        profile.launch_args = vec!["-windowed".to_string()];
        profile.extra.insert("save_set".to_string(), serde_json::json!("vault-p"));
        profile.extra.insert("display_name".to_string(), serde_json::json!("Racing"));
        profile.extra.insert("online_policy".to_string(), serde_json::json!("single-player"));
        write_profile_json(&root, &profile).fixture("write launch settings");
        assert!(!environment_status(&root, "p").fixture("status").stale, "launch settings deploy nothing");

        profile.extra.insert("skip_files".to_string(), serde_json::json!(["mod.dat"]));
        write_profile_json(&root, &profile).fixture("skip a file");
        assert!(environment_status(&root, "p").fixture("status").stale, "a skipped file changes what deploys");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn an_environment_recorded_in_the_earlier_revision_form_is_rebuilt_before_a_launch()
    {
        // An environment built before launch settings were left out of the
        // revision recorded the whole profile file. That revision still
        // counts, but the save vault a launch binds would make it stale part
        // way through the launch, so preparing the launch rebuilds it first.
        let root = fixture();
        build_environment(&root, "p").fixture("build");
        let mut manifest = read_manifest(&root, "p").fixture("read manifest").fixture("manifest");
        let earlier = super::super::inputs_revision::earlier_profile_inputs_revision(&root, "p");
        manifest.inputs_revision = Some(earlier.fixture("earlier revision"));
        write_manifest_file(&root, "p", &manifest).fixture("record the earlier revision");
        assert!(!environment_status(&root, "p").fixture("status").stale, "an earlier revision still counts");

        let rebuilt = prepare_environment_for_launch(&root, "p").fixture("prepare");
        assert!(rebuilt.is_some(), "rebuilt to record the current form");
        let again = prepare_environment_for_launch(&root, "p").fixture("prepare again");
        assert!(again.is_none(), "current once rebuilt");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
