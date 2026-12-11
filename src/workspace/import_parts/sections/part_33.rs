    #[test]
    fn root_drift_reports_added_removed_and_changed_sources()
    {
        let stored = vec![
            ("models".to_string(), "data".to_string()),
            ("old".to_string(), "modloader".to_string()),
        ];
        let planned = vec![
            ("models".to_string(), "models".to_string()),
            ("new".to_string(), ".".to_string()),
        ];
        let drift = root_drift(&stored, &planned);
        assert!(!drift.is_empty());
        assert_eq!(
            drift.changed,
            vec![("models".to_string(), "data".to_string(), "models".to_string())]
        );
        assert_eq!(drift.removed, vec![("old".to_string(), "modloader".to_string())]);
        assert_eq!(drift.added, vec![("new".to_string(), ".".to_string())]);
    }
