
    #[test]
    fn winner_overrides_suppress_losing_mods()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-winner-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let winners = BTreeMap::from([("CLEO/shared.cs".to_string(), "winner".to_string())]);
        let dest = root.join("CLEO").join("shared.cs");
        let losing = CopyPolicy {
            skip: &[],
            winners: Some(&winners),
            winner_provides: None,
            mod_id: "loser",
        };
        assert!(!has_destination_winner_allowance(&losing, &dest, &root));
        let winning = CopyPolicy {
            skip: &[],
            winners: Some(&winners),
            winner_provides: None,
            mod_id: "winner",
        };
        assert!(has_destination_winner_allowance(&winning, &dest, &root));
        let unrelated = root.join("CLEO").join("other.cs");
        assert!(has_destination_winner_allowance(&losing, &unrelated, &root));
        // When the winner's files are known, its claim decides only the files
        // it provides: one it lacks stays with the mod that has it.
        let provides = BTreeMap::from([(
            "winner".to_string(),
            WinnerFiles::Known(BTreeSet::from(["cleo/other-file.cs".to_string()])),
        )]);
        let known = CopyPolicy {
            winner_provides: Some(&provides),
            ..losing
        };
        assert!(
            has_destination_winner_allowance(&known, &dest, &root),
            "a winner that does not provide the file suppresses nothing"
        );
        let provides = BTreeMap::from([(
            "winner".to_string(),
            WinnerFiles::Known(BTreeSet::from(["cleo/shared.cs".to_string()])),
        )]);
        let known = CopyPolicy {
            winner_provides: Some(&provides),
            ..losing
        };
        assert!(!has_destination_winner_allowance(&known, &dest, &root));
        // A winner whose files are only known once extracted keeps its claim;
        // one the run does not deploy (absent) decides nothing.
        let provides = BTreeMap::from([("winner".to_string(), WinnerFiles::Unlisted)]);
        let unlisted = CopyPolicy {
            winner_provides: Some(&provides),
            ..losing
        };
        assert!(!has_destination_winner_allowance(&unlisted, &dest, &root));
        let provides = WinnerProvides::new();
        let left_out = CopyPolicy {
            winner_provides: Some(&provides),
            ..losing
        };
        assert!(has_destination_winner_allowance(&left_out, &dest, &root));
        // Claims name every matching override; reporters and preflight use them
        // to decide the effective winner without re-implementing matching.
        assert_eq!(
            winner_claims(&winners, "CLEO/shared.cs"),
            vec!["winner".to_string()]
        );
        assert!(winner_claims(&winners, "data/other.cs").is_empty());
        let with_name_only = BTreeMap::from([("shared.cs".to_string(), "winner".to_string())]);
        assert_eq!(
            winner_claims(&with_name_only, "CLEO/shared.cs"),
            vec!["winner".to_string()]
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }
