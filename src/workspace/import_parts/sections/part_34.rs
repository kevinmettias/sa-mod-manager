
    #[test]
    fn identical_roots_have_no_drift()
    {
        let roots = vec![("models".to_string(), "models".to_string())];
        assert!(root_drift(&roots, &roots).is_empty());
        assert_eq!(root_key(""), ".");
        assert_eq!(root_key("ModLoader\\"), "modloader");
    }
