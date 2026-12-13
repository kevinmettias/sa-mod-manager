



    #[test]
    fn a_selected_overlay_applies_after_the_pack_it_overlays()
    {
        let root = test_root("overlay_order");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).expect("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("source");
        fs::create_dir_all(source.join("Base")).expect("create fixture");
        fs::create_dir_all(source.join("Alt")).expect("create fixture");
        for file in a_selected_overlay_applies_after_the_pack_it_overlays_cases()
        {
            fs::write(source.join("Base").join(file), b"base").expect("write fixture");
        }
        for file in a_selected_overlay_applies_after_the_pack_it_overlays_cases_2()
        {
            fs::write(source.join("Alt").join(file), b"alt").expect("write fixture");
        }
        let report = analyze_package(&source, &game_root).expect("analyze fixture");
        let mut options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        options.includes.insert("Base".to_string());
        options.includes.insert("Alt".to_string());
        let plan = build_install_plan(&report, &options);
        let position = |source: &str| {
            return plan
                .operations
                .iter()
                .position(|operation| operation.source_root.eq_ignore_ascii_case(source))
                // a panic here is the test's failure signal, and a failed assertion has no caller to recover
                .unwrap_or_else(|| panic!("no operation for {source}"));
        };
        assert!(
            position("Base") < position("Alt"),
            "the chosen overlay must copy after the base so its shared file wins: {:?}",
            plan.operations
                .iter()
                .map(|operation| &operation.source_root)
                .collect::<Vec<_>>()
        );
        // `install --permanent` orders the plan for apply; that must keep the
        // overlay after its base too.
        let mut plan = plan;
        crate::planning::sort_operations_for_apply(&mut plan);
        let applied = |source: &str| {
            return plan
                .operations
                .iter()
                .position(|operation| operation.source_root.eq_ignore_ascii_case(source))
                // a panic here is the test's failure signal, and a failed assertion has no caller to recover
                .unwrap_or_else(|| panic!("no operation for {source}"));
        };
        assert!(
            applied("Base") < applied("Alt"),
            "apply ordering must not move the overlay before its base: {:?}",
            plan.operations
                .iter()
                .map(|operation| &operation.source_root)
                .collect::<Vec<_>>()
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }



    /// Cases for `a_selected_overlay_applies_after_the_pack_it_overlays`, declared apart from the logic that reads them.
    fn a_selected_overlay_applies_after_the_pack_it_overlays_cases() -> Vec<&'static str>
    {
        return vec!["a.txd", "b.txd", "c.txd"];
    }

    /// Cases for `a_selected_overlay_applies_after_the_pack_it_overlays`, declared apart from the logic that reads them.
    fn a_selected_overlay_applies_after_the_pack_it_overlays_cases_2() -> Vec<&'static str>
    {
        return vec!["a.txd", "d.txd"];
    }