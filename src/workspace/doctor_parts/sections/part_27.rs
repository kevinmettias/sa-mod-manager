
    #[test]
    fn identity_root_override_marks_the_live_folder_managed()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-identity-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("modloader").join("Immersive Weapons Pack"))
            .expect("create fixture");
        let dir = state_directory(&root)
            .join("mods")
            .join("immersive_weapons_pack");
        fs::create_dir_all(&dir).expect("create fixture");
        let config_path = dir.join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"immersive_weapons_pack","name":"Immersive Weapons Pack","package":"{}","enabled":true,"install_roots":[{{"source":"Files","target":".","kind":"direct","enabled":true,"optional":false}}]}}"#,
                dir.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).expect("create fixture");
        fs::write(
            profiles.join("stress.json"),
            format!(
                r#"{{"version":1,"name":"stress","mods":[{{"id":"immersive_weapons_pack","enabled":true,"load_order":100,"config":"{}","root_overrides":{{"Files":{{"target":"modloader/Immersive Weapons Pack"}}}}}}]}}"#,
                config_path.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
        set_active_profile(&root, "stress").expect("set active profile");

        let mut findings = Vec::new();
        super::collect_unmanaged_modloader_findings(&root, &root, &mut findings);
        assert!(
            !findings
                .iter()
                .any(|finding| finding.id == "modloader.unmanaged_matched_folder"),
            "the profile's identity root owns the live folder: {findings:?}"
        );
        assert!(!findings.iter().any(|finding| finding.id == "modloader.unmanaged_folders"));
        remove_fixture(&root);
    }
