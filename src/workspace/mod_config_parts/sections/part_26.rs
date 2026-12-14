
    #[test]
    fn a_stored_selection_is_reused_only_when_the_caller_names_none()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-stored-includes-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let package = PathBuf::from("C:/pkg.zip");
        let dir = state_directory(&root).join("mods").join(package_id(&package));
        fs::create_dir_all(&dir).expect("create fixture");
        fs::write(
            dir.join("mod.json"),
            r#"{"version":1,"id":"pkg","package":"C:/pkg.zip","included_options":["en"]}"#,
        )
        .expect("write fixture");
        let mut includes = BTreeSet::new();
        apply_stored_includes(&mut includes, &root, &package_id(&package), &[]);
        assert_eq!(includes, BTreeSet::from(["en".to_string()]));
        let mut chosen = BTreeSet::from(["Optionals/HD".to_string()]);
        apply_stored_includes(&mut chosen, &root, &package_id(&package), &[]);
        assert_eq!(chosen, BTreeSet::from(["Optionals/HD".to_string()]));
        fs::remove_dir_all(&root).expect("remove fixture");
    }
