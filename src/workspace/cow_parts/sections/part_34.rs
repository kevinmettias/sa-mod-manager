
    #[test]
    fn disk_space_shortfall_reserves_room_and_reports_both_sides()
    {
        assert!(disk_space_shortfall(0, SAMPLE_DISK_SHORTFALL_INPUT).is_none());
        let (needed, available) = disk_space_shortfall(0, SAMPLE_DISK_AVAILABLE)
            .expect("the reserve alone can fail");
        assert_eq!(needed, SAMPLE_DISK_NEEDED);
        assert_eq!(available, SAMPLE_DISK_AVAILABLE);
        assert!(
            disk_space_shortfall(u64::MAX, 0).is_some(),
            "saturating arithmetic does not wrap to a false pass"
        );
        assert!(free_space_bytes(&env::temp_dir()).is_some());
    }
