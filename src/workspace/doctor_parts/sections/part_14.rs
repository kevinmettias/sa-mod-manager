
    #[test]
    fn doctor_names_a_library_folder_an_aborted_import_left_behind()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-library-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        // A kept, referenced library carries its import manifest.
        let kept = state.join("library").join("kept");
        fs::create_dir_all(kept.join("source")).expect("create fixture");
        fs::write(kept.join("source").join("x.cs"), b"x").expect("write fixture");
        fs::write(kept.join("import.json"), b"{}").expect("write fixture");
        fs::create_dir_all(state.join("mods").join("kept")).expect("create fixture");
        fs::write(
            state.join("mods").join("kept").join("mod.json"),
            format!(
                r#"{{"version":1,"id":"kept","package":"x","source_root":"{}","enabled":true,"install_roots":[]}}"#,
                kept.join("source").display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
        // The failed encrypted import left an empty folder and no manifest.
        fs::create_dir_all(state.join("library").join("aborted")).expect("create fixture");

        let report = collect_doctor_report(&root).expect("doctor report");
        let finding = report
            .findings
            .iter()
            .find(|finding| finding.id == "library.unreferenced")
            .expect("aborted library is named");
        assert!(
            finding.evidence.iter().any(|line| line == "aborted"),
            "{:?}",
            finding.evidence
        );
        assert!(
            !finding.evidence.iter().any(|line| line == "kept"),
            "a referenced library with a manifest is not reported: {:?}",
            finding.evidence
        );
        remove_fixture(&root);
    }
