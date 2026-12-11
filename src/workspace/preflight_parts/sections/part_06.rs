
    #[test]
    fn review_gating_names_only_unapproved_risky_shapes()
    {
        assert!(shape_requires_review("direct-game-tree"));
        assert!(shape_requires_review("img-pack"));
        assert!(shape_requires_review("installer-payload"));
        assert!(!shape_requires_review("root-asi"));
        assert!(!shape_requires_review("cleo-package"));
    }
