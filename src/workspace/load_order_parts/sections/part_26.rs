
    #[test]
    fn bethesda_import_can_disable_an_unstarred_plugin()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-order-bethesda-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).fixture("create fixture state");
        let profile = ProfileJson {
            name: "plugins".to_string(),
            mods: vec![
                export_entry("keeper", ProfileModActivation::Enabled, 0),
                export_entry("off", ProfileModActivation::Enabled, 1),
            ],
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write fixture profile");
        let list = root.join("plugins.txt");
        fs::write(&list, "*keeper\noff\n").fixture("write list");
        let imported = import_profile_order(
            &root,
            "plugins",
            &list,
            ImportOrderOptions {
                format: ExternalOrderFormat::Bethesda,
                apply_activation: true,
                dry_run: false,
            },
        )
        .fixture("import list");
        assert_eq!(imported.activated, 0);
        assert_eq!(imported.deactivated, 1);
        let read = load_profile_for_edit(&root, "plugins").fixture("read profile");
        let off = read
            .mods
            .iter()
            .find(|entry| entry.id == "off")
            .fixture("off is present");
        assert!(
            !off.enabled,
            "an unprefixed plugins.txt line disables the plugin"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
