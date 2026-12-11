
    #[test]
    fn a_finalized_session_cannot_transition_again()
    {
        let SessionFixture { root, live } = fixture();
        let mut record = session_record(&root, "s", &live, "finalized");
        assert!(record
            .transition(SessionState::Captured)
            .is_err());
        assert!(record.transition(SessionState::Finalized).is_ok());
        assert_eq!(record.state, "finalized");
        fs::remove_dir_all(&root).ok();
    }
