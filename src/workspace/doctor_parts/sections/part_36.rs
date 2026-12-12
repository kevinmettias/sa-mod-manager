    #[test]
    fn a_folder_a_permanent_install_wrote_is_not_reported_unmanaged()
    {
        // A permanent install writes its ModLoader folder and records it in
        // a journal, which uninstalls it; it keeps no mod config. Doctor knew
        // folders only from mod configs, so it reported the install's folder
        // as one the manager cannot disable or remove, and suggested adopting
        // it as if it had been put there by hand.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-installed-folder-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game = root.join("game");
        fs::create_dir_all(game.join("modloader").join("Mystery Mod")).fixture("create fixture");
        fs::write(game.join("gta_sa.exe"), b"exe").fixture("write exe");
        let package = root.join("CarPack");
        fs::create_dir_all(package.join("CarPack")).fixture("create package");
        fs::write(package.join("CarPack").join("infernus.dff"), b"model").fixture("write model");
        let options = CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let report = crate::planning::analyze_package(&package, &game).fixture("analyze");
        let plan = crate::planning::build_install_plan(&report, &options);
        crate::planning::apply_install_plan_with_overrides(&package, &plan, &[]).fixture("install");
        let installed: Vec<String> = fs::read_dir(game.join("modloader"))
            .fixture("list modloader")
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .filter(|name| name != "Mystery Mod")
            .collect();
        assert_eq!(installed.len(), 1, "the install wrote one ModLoader folder: {installed:?}");

        let mut findings = Vec::new();
        super::collect_unmanaged_modloader_findings(&game, &game, &mut findings);

        let reported: Vec<&String> = findings.iter().flat_map(|finding| finding.evidence.iter()).collect();
        assert!(!reported.contains(&&installed[0]), "the installed folder is managed: {reported:?}");
        assert!(reported.iter().any(|item| *item == "Mystery Mod"), "a hand-made folder still is: {reported:?}");
        remove_fixture(&root);
    }
