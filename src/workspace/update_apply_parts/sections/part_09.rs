
    #[test]
    fn a_rolled_back_batch_cannot_transition_again()
    {
        let mut batch = UpdateBatch {
            version: 1,
            batch_id: "b".to_string(),
            plan_id: "p".to_string(),
            created_unix: 1,
            profile: "default".to_string(),
            profile_revision: None,
            items: Vec::new(),
            status: "rolled-back".to_string(),
            snapshot: None,
            environment_root: None,
            notes: Vec::new(),
        };
        assert!(batch.transition(BatchState::Applied).is_err());
        assert!(batch.transition(BatchState::RolledBack).is_ok());
        assert_eq!(batch.status, "rolled-back");
    }
