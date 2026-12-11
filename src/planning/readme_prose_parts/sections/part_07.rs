
    #[test]
    fn requirement_targets_name_tools_files_and_drop_state_words()
    {
        assert_eq!(
            requirement_target_from_raw("You need OpenIV to install these files").as_deref(),
            Some("OpenIV")
        );
        assert_eq!(
            requirement_target_from_raw("You need gameconfig.xml for this").as_deref(),
            Some("gameconfig.xml")
        );
        assert_eq!(
            requirement_target_from_raw(
                "You'll need scripthook installed for the latest version"
            )
            .as_deref(),
            Some("scripthook")
        );
        assert_eq!(
            requirement_target_from_raw(
                "you will need to either download a custom gameconfig.xml file"
            )
            .as_deref(),
            Some("gameconfig.xml")
        );
        assert_eq!(
            requirement_target_from_raw("languages that need ?, download the other on mixmods"),
            None,
            "a redirect verb is not a named requirement"
        );
        assert_eq!(
            requirement_target_from_raw(
                "you will need to either edit the new one or download the updated custom gameconfig file by its author"
            )
            .as_deref(),
            Some("gameconfig file"),
            "an artifact named without an extension is still the target"
        );
    }
