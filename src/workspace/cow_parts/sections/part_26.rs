
    #[test]
    fn every_edit_a_run_honours_marks_the_environment_stale()
    {
        // Staleness compared only enabled ids, order, config paths and tree
        // hashes. A skip, a winner, a mod's own config or the ModLoader
        // priorities changed what a run deploys while the environment still
        // read as current, so Play launched the old files.
        type PathEdit<'a> = (&'a str, Box<dyn Fn(&Path)>);
        let edits: Vec<PathEdit<'_>> = vec![
            (
                "skip a file",
                Box::new(|root: &Path| {
                    crate::workspace::set_profile_skip_file(root, "p", "mod.dat", ProfileModActivation::Enabled).fixture("skip");
                }),
            ),
            (
                "choose a winner",
                Box::new(|root: &Path| {
                    crate::workspace::set_profile_winner(root, "p", "data/mod.dat", Some("m")).fixture("winner");
                }),
            ),
            (
                "turn the mod's config off",
                Box::new(|root: &Path| {
                    let path = state_directory(root).join("mods").join("m").join("mod.json");
                    let text = fs::read_to_string(&path).fixture("read config");
                    fs::write(&path, text.replace(r#""enabled":true,"install_roots""#, r#""enabled":false,"install_roots""#))
                        .fixture("write config");
                }),
            ),
            (
                "set a ModLoader priority",
                Box::new(|root: &Path| {
                    crate::workspace::write_modloader_overrides(
                        &state_directory(root),
                        "p",
                        &BTreeMap::from([("m".to_string(), 0)]),
                    )
                    .fixture("write overrides");
                }),
            ),
        ];
        for (edit, apply) in edits
        {
            let root = fixture();
            build_environment(&root, "p").fixture("build");
            assert!(!environment_status(&root, "p").fixture("status").stale, "{edit}: fresh build");
            apply(&root);
            assert!(environment_status(&root, "p").fixture("status").stale, "{edit}: marks it stale");
            fs::remove_dir_all(&root).fixture("remove fixture");
        }
    }
