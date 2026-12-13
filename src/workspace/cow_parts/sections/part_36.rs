
    #[test]
    fn build_reports_file_progress_to_the_caller()
    {
        let root = fixture();
        // the callback runs on this thread inside the test body, and a runtime cell is the simplest way to collect from it
        let seen = std::cell::RefCell::new(Vec::new());
        let callback = |progress: CowBuildProgress| {
            seen.borrow_mut().push(progress);
        };
        // callers pass different closures, so the callback is type-erased on purpose to keep one call signature
        let callback_ref: &dyn Fn(CowBuildProgress) = &callback;
        let report = build_environment_with_options_and_progress(
            &root,
            "p",
            CowBuildOptions::default(),
            Some(callback_ref),
        )
        .fixture("build");
        let seen = seen.into_inner();
        assert!(seen.iter().any(|progress| progress.phase == "base"));
        assert!(seen.iter().any(|progress| progress.phase == "overlay"));
        let last = seen.last().fixture("progress was reported");
        assert_eq!(last.phase, "finalizing");
        assert_eq!(last.files_done, last.files_total);
        assert!(last.files_total >= report.stats.base.files);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
