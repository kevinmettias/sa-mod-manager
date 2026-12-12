
    #[test]
    fn doctor_reports_another_managed_modloader_profile_left_active()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-managed-profile-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(&state).expect("create fixture");
        fs::create_dir_all(root.join("modloader")).expect("create fixture");
        fs::write(state.join("active-profile"), b"stress-test").expect("write fixture");
        fs::write(
            root.join("modloader").join("modloader.ini"),
            "[Folder.Config]\nProfile = SAMM_save-july-2026\n",
        )
        .expect("write fixture");

        let mut findings = Vec::new();
        super::collect_modloader_ini_findings(&root, &root, &mut findings);
        let finding = findings
            .iter()
            .find(|finding| finding.id == "activation.managed_profile_inactive")
            .expect("another managed profile left active is reported");
        assert!(
            finding.detail.contains("SAMM_save-july-2026")
                && finding.detail.contains("SAMM_stress-test")
                && finding.detail.contains("not been materialized"),
            "{finding:?}"
        );
        remove_fixture(&root);
    }

    #[test]
    fn a_manual_edit_journal_is_not_reported_as_a_run_pending_cleanup()
    {
        const FINISHED_UNIX: u64 = 2;
        const MANUAL_JOURNAL_AGE_SECS: u64 = 60;
        // Doctor's own fixes (a ModLoader prune, a priority apply) are
        // journaled edits. The newest journal of any kind was taken as the
        // last run: having no launch outcome, it was reported as a run to
        // clean up (cleaning it up undoes the fix), and it hid the real
        // failed run before it.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-manual-journal-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let journals = state.join("journals");
        fs::create_dir_all(&journals).expect("create fixture");
        let run = journals.join("run-1.journal");
        fs::write(&run, "version=1\ntxid=run-1\nprofile=p\nmode=ephemeral-run\ncreated_unix=1\n")
            .expect("write run journal");
        crate::planning::write_run_outcome(
            &state,
            &crate::planning::RunOutcome {
                version: 1,
                txid: crate::planning::txid_from_journal(&run),
                profile: "p".to_string(),
                result: crate::planning::RUN_RESULT_GAME_ERROR.to_string(),
                exit_code: Some(1),
                duration_ms: None,
                launch_args: Vec::new(),
                started_unix: 1,
                finished_unix: FINISHED_UNIX,
            },
        )
        .expect("record the failed run");
        let manual = journals.join("manual-modloader-prune-2.journal");
        fs::write(&manual, "version=1\ntxid=manual-modloader-prune-2\nmode=manual-edit\ncreated_unix=2\n")
            .expect("write manual journal");
        fs::OpenOptions::new()
            .write(true)
            .open(&manual)
            .and_then(|file| file.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(MANUAL_JOURNAL_AGE_SECS)))
            .expect("the manual edit is the newest journal");

        let mut findings = Vec::new();
        super::collect_run_findings(&root, &mut findings);

        let ids: Vec<&str> = findings.iter().map(|finding| finding.id.as_str()).collect();
        assert!(ids.contains(&"run.last_failed"), "the failed run is still reported: {ids:?}");
        assert!(!ids.contains(&"run.pending_cleanup"), "a manual edit is no run: {ids:?}");
        remove_fixture(&root);
    }
