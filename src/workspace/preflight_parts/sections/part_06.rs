
    #[test]
    fn review_gating_names_only_unapproved_risky_shapes()
    {
        assert!(has_review_requirement("direct-game-tree"));
        assert!(has_review_requirement("img-pack"));
        assert!(has_review_requirement("installer-payload"));
        assert!(!has_review_requirement("root-asi"));
        assert!(!has_review_requirement("cleo-package"));
    }
