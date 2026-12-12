
    #[test]
    fn matched_unmanaged_folders_are_not_advertised_as_adoptable()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-unmanaged-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("modloader").join("Immersive Weapons Pack"))
            .expect("create fixture");
        fs::create_dir_all(root.join("modloader").join("Mystery Mod"))
            .expect("create fixture");
        let dir = state_directory(&root)
            .join("mods")
            .join("immersive_weapons_pack");
        fs::create_dir_all(&dir).expect("create fixture");
        fs::write(
            dir.join("mod.json"),
            format!(
                r#"{{"version":1,"id":"immersive_weapons_pack","name":"Immersive Weapons Pack","package":"{}","enabled":true,"install_roots":[{{"source":"Files","target":".","kind":"direct","enabled":true,"optional":false}}]}}"#,
                dir.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");

        let mut findings = Vec::new();
        super::collect_unmanaged_modloader_findings(&root, &root, &mut findings);
        let matched = findings
            .iter()
            .find(|finding| finding.id == "modloader.unmanaged_matched_folder")
            .expect("the matched folder has its own finding");
        assert!(matched.title.contains("Immersive Weapons Pack"));
        assert!(matched.title.contains("immersive_weapons_pack"));
        assert!(
            matched
                .suggested_fix
                .as_deref()
                .unwrap_or("")
                .contains("identity root")
        );
        // The generic adopt suggestion covers only the folder nothing matches.
        let generic = findings
            .iter()
            .find(|finding| finding.id == "modloader.unmanaged_folders")
            .expect("the unmatched folder keeps the adopt finding");
        assert!(generic.evidence.iter().any(|item| item == "Mystery Mod"));
        assert!(!generic
            .evidence
            .iter()
            .any(|item| item == "Immersive Weapons Pack"));
        remove_fixture(&root);
    }
