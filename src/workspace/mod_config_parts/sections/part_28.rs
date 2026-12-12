
    #[test]
    fn repairing_a_mod_config_updates_only_the_package_path()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-lossy-config-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let config_dir = state.join("mods").join("moved");
        fs::create_dir_all(&config_dir).fixture("create fixture");
        let real = root.join("Anima\u{00e7}\u{00e3}o.7z");
        fs::write(&real, b"archive").fixture("write fixture");
        let mojibake = real
            .display()
            .to_string()
            .replace('\u{00e7}', "\u{00c3}\u{00a7}")
            .replace('\u{00e3}', "\u{00c3}\u{00a3}");
        let config_path = config_dir.join("mod.json");
        fs::write(
            &config_path,
            serde_json::to_string_pretty(&serde_json::json!({
                "version": 1,
                "id": "moved",
                "package": mojibake,
                "enabled": true,
                "hand_note": "keep me",
                "install_roots": [{"source": "files", "target": "CLEO", "kind": "cleo", "enabled": true, "optional": false}]
            }))
            .fixture("serialize config"),
        )
        .fixture("write config");
        let repaired = repair_mod_config_package(&root, "moved").fixture("repair");
        assert_eq!(repaired, real);
        let written: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(&config_path).fixture("read config"),
        )
        .fixture("parse config");
        assert_eq!(written["package"], real.display().to_string());
        assert_eq!(written["hand_note"], "keep me");
        assert_eq!(written["install_roots"][0]["target"], "CLEO");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn an_openiv_package_in_a_copied_folder_stays_a_manual_step()
    {
        // A folder the plan copies covered every manual step inside it, so
        // an `.oiv` shipped beside the mod's `.asi` was dropped from the mod's
        // steps: mod info, preflight and the completion gate never asked for
        // the OpenIV install, which a loose copy does not perform.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-oiv-step-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("create game");
        fs::write(game_root.join("GTA5.exe"), b"exe").fixture("write exe");
        let package = root.join("ModName");
        fs::create_dir_all(package.join("ModName")).fixture("create package");
        fs::write(package.join("ModName").join("ModName.asi"), b"asi").fixture("write asi");
        fs::write(package.join("ModName").join("ModName.oiv"), b"oiv").fixture("write oiv");
        let report = analyze_package(&package, &game_root).fixture("analyze");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        assert!(
            report.manual_payloads.iter().any(|payload| payload.path.ends_with(".oiv")),
            "the analysis records the OpenIV step: {:?}",
            report.manual_payloads
        );

        let steps = manual_payloads_not_planned(&report, &plan);

        assert!(
            steps.iter().any(|payload| payload.path.ends_with("ModName.oiv")),
            "the OpenIV package is still a step: {:?} with operations {:?}",
            steps,
            plan.operations.iter().map(|operation| &operation.source_root).collect::<Vec<_>>()
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
