

    #[test]
    fn a_bundle_is_named_by_the_profile_it_was_exported_from()
    {
        // A profile is identified by its file. One copied in Explorer keeps
        // the original's name inside, and the bundle carried that name, so
        // importing the copy's bundle collided with, or with --force
        // overwrote, the original profile.
        let root = bundle_root("named-by-file");
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).fixture("create profiles");
        for file in a_bundle_is_named_by_the_profile_it_was_exported_from_cases()
        {
            fs::write(profiles.join(file), r#"{"version":1,"name":"original","mods":[]}"#)
                .fixture("write profile");
        }
        let export = export_profile_bundle(&root, "copy", None).fixture("export");
        fs::remove_file(profiles.join("copy.json")).fixture("remove the copy");

        let import = import_profile_bundle(BundleImportRequest {
        game_root: &root,
        bundle_path: Path::new(&export.path),
        name_override: None,
        force: false,
        activate: false,
    })
            .fixture("the copy imports as itself");

        assert_eq!(import.profile, "copy");
        assert_eq!(
            fs::read_to_string(profiles.join("original.json")).fixture("read original"),
            r#"{"version":1,"name":"original","mods":[]}"#,
            "the original is untouched"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    /// Cases for `a_bundle_is_named_by_the_profile_it_was_exported_from`, declared apart from the logic that reads them.
    fn a_bundle_is_named_by_the_profile_it_was_exported_from_cases() -> Vec<&'static str>
    {
        return vec!["original.json", "copy.json"];
    }