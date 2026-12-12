

    #[test]
    fn two_openiv_packages_with_one_file_name_do_not_collide()
    {
        // Unrelated mods often name their OpenIV package `Install.oiv`. The
        // name says nothing about where it writes (its assembly does, and
        // those targets are compared on their own), so two of them were a
        // false "apply one" warning.
        let installer = |path: &str| ManualPayload {
            path: path.to_string(),
            tool: "OpenIV".to_string(),
            reason: String::new(),
            readme_evidence: None,
            choice_group: None,
        };
        let first = vec![installer("Install.oiv")];
        let second = vec![installer("install.OIV")];
        let mods = vec![("a".to_string(), first.as_slice()), ("b".to_string(), second.as_slice())];

        assert!(manual_step_collisions_from(&mods).is_empty());
    }

    #[test]
    fn shared_external_tool_paths_are_reported_as_collisions()
    {
        let payload = |path: &str| ManualPayload {
            path: path.to_string(),
            tool: "OpenIV".to_string(),
            reason: String::new(),
            readme_evidence: None,
            choice_group: None,
        };
        let first = vec![
            payload("update/GTAIV.EFLC.FusionFix/IV/GTAIV.FusionFix.img"),
            payload("unique.img"),
        ];
        let second = vec![payload(
            "UPDATE/gtaiv.eflc.fusionfix/iv/GTAIV.FusionFix.img",
        )];
        let uninstall = vec![ManualPayload {
            path: "update/GTAIV.EFLC.FusionFix/IV/GTAIV.FusionFix.img".to_string(),
            tool: "uninstall".to_string(),
            reason: String::new(),
            readme_evidence: None,
            choice_group: None,
        }];
        let mods = vec![
            ("a".to_string(), first.as_slice()),
            ("b".to_string(), second.as_slice()),
            ("c".to_string(), uninstall.as_slice()),
        ];
        let collisions = manual_step_collisions_from(&mods);
        assert_eq!(collisions.len(), 1, "only the shared install path collides");
        assert_eq!(
            collisions[0].providers,
            vec!["a".to_string(), "b".to_string()],
            "uninstallers are removal steps, not shared targets"
        );
    }
