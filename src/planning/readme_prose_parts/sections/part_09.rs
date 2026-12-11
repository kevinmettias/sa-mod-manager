
    #[test]
    fn review_reasons_are_shown_for_non_auto_instructions()
    {
        let reasons = vec![
            "install/copy verb present".to_string(),
            "source not found".to_string(),
        ];
        assert_eq!(
            review_reason_note(&reasons, ReviewNote::NeedsReview),
            " (source not found)"
        );
        assert_eq!(review_reason_note(&reasons, ReviewNote::AutoProposed), "");
        assert_eq!(review_reason_note(&[], ReviewNote::NeedsReview), "");
    }
