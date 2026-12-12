    #[test]
    fn a_run_already_cleaned_up_is_not_reported_pending()
    {
        // A run prepared without a launch records no launch outcome. Doctor
        // took that alone to mean the run was still in the game folder, and
        // asked for a cleanup the run had already had.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-cleaned-run-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let journals = state_directory(&root).join("journals");
        fs::create_dir_all(&journals).fixture("create journals");
        let header = "version=1\ndirs=journaled\ntxid=run-p-1\nprofile=p\nmode=ephemeral-run\ncreated_unix=1\n";
        fs::write(journals.join("run-p-1.journal"), format!("{header}rolled_back=2\n")).fixture("write a cleaned journal");

        let mut findings = Vec::new();
        collect_run_findings(&root, &mut findings);

        assert!(
            !findings.iter().any(|finding| finding.id == "run.pending_cleanup"),
            "{:?}",
            findings.iter().map(|finding| &finding.id).collect::<Vec<_>>()
        );

        fs::write(journals.join("run-p-1.journal"), header).fixture("write an applied journal");
        let mut findings = Vec::new();
        collect_run_findings(&root, &mut findings);
        assert!(findings.iter().any(|finding| finding.id == "run.pending_cleanup"), "a run still applied is reported");
        remove_fixture(&root);
    }
