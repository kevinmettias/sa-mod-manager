
    #[test]
    fn capped_evidence_counts_what_it_leaves_out()
    {
        let entries = (1..=SAMPLE_ENTRY_COUNT).map(|entry_index| format!("entry {entry_index}")).collect();
        let capped = capped_evidence(entries, EVIDENCE_LIMIT, "entry(s)");
        assert_eq!(capped.len(), EVIDENCE_LIMIT + 1);
        assert_eq!(capped[EVIDENCE_LIMIT - 1], "entry 5");
        assert_eq!(capped[EVIDENCE_LIMIT], "… 2 more entry(s)");
        assert_eq!(
            capped_evidence(vec!["only".to_string()], EVIDENCE_LIMIT, "entry(s)"),
            vec!["only".to_string()],
            "a list shorter than the limit gains no note"
        );
    }

    #[test]
    fn a_deploy_is_not_evidence_for_a_profile_whose_skips_changed_since()
    {
        // The gate tied deploy evidence to a hash of enabled mod ids, order,
        // config paths and source trees, so a skip, a winner, an option or
        // a ModLoader priority changed after the deploy still read as the
        // current profile revision, validated by that deploy.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gate-revision-{}-{}",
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
        profile.extra.insert("skip_files".to_string(), serde_json::json!(["weapon.dat"]));
        write_profile_json(&root, &profile).fixture("skip a file");

        let report = collect_completion_gate(&root, "p").fixture("gate");

        let deploy = report.items.iter().find(|item| item.id == "deploy").fixture("deploy item");
        assert_eq!(deploy.status, GateStatus::Attention, "{}", deploy.detail);
        assert!(deploy.detail.contains("profile changed since"), "{}", deploy.detail);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
