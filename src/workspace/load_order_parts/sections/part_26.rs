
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

    #[test]
    fn a_rule_naming_a_disabled_mod_does_not_move_a_namesake()
    {
        // `fix` loads after `base` by the user's rule. Disabling `fix` made the
        // rule's exact id match nothing, so the token fell back to matching
        // any enabled mod whose name contains it, and the solve moved
        // `fix_hd` after `base` though no rule names it.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-order-disabled-namesake-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).fixture("create fixture state");
        let profile = ProfileJson {
            name: "namesake".to_string(),
            mods: vec![
                export_entry("fix_hd", ProfileModActivation::Enabled, 0),
                export_entry("base", ProfileModActivation::Enabled, 1),
                export_entry("fix", ProfileModActivation::Disabled, SAMPLE_TWO),
            ],
            load_order_rules: vec![ProfileOrderRule {
                before: "base".to_string(),
                after: "fix".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write fixture profile");
        let report = plan_load_order(&root, "namesake").fixture("plan order");
        let order: Vec<&str> = report.order.iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!(order, vec!["fix_hd", "base"], "no rule names fix_hd");
        let rule = report
            .constraints
            .iter()
            .find(|constraint| constraint.source == "user")
            .fixture("the user rule is reported");
        assert_eq!(rule.status, LOAD_ORDER_STATUS_MISSING, "the rule waits for its mod");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
