
    #[test]
    fn launch_defaults_apply_under_profile_settings()
    {
        // Explicit defaults keep this independent of the developer's config file.
        let defaults = vec!["-nointro".to_string()];
        // A profile with its own args ignores the default; an empty profile uses it.
        assert_eq!(
            resolve_launch_args(vec!["-window".to_string()], &defaults),
            vec!["-window".to_string()]
        );
        assert_eq!(resolve_launch_args(Vec::new(), &defaults), defaults);

        // Env merges with the config default as the base; a profile key overrides.
        let default_env = BTreeMap::from([
            ("A".to_string(), "1".to_string()),
            ("B".to_string(), "1".to_string()),
        ]);
        let profile_env = BTreeMap::from([
            ("B".to_string(), "2".to_string()),
            ("C".to_string(), "3".to_string()),
        ]);
        let merged = resolve_launch_environment(profile_env, &default_env);
        assert_eq!(merged.get("A").map(String::as_str), Some("1"));
        assert_eq!(merged.get("B").map(String::as_str), Some("2"));
        assert_eq!(merged.get("C").map(String::as_str), Some("3"));
    }
