
    #[test]
    fn unexpected_executable_content_blocks_verification()
    {
        let root = fixture();
        build_environment(&root, "p").fixture("build");
        let injected = environment_root(&root, "p").join("evil.asi");
        fs::write(&injected, b"payload").fixture("inject");
        let verify = verify_environment(&root, "p").fixture("verify");
        assert!(!verify.ok);
        assert_eq!(verify.unsafe_unexpected, vec!["evil.asi".to_string()]);
        assert!(verify.unexpected.contains(&"evil.asi".to_string()));
        assert!(verify
            .notes
            .iter()
            .any(|note| note.contains("block verification")));

        // A log/cache file is reported but does not block.
        fs::remove_file(&injected).fixture("remove injected");
        fs::write(
            environment_root(&root, "p").join("game.log"),
            b"log",
        )
        .fixture("log");
        let verify = verify_environment(&root, "p").fixture("verify");
        assert!(verify.ok);
        assert_eq!(verify.unsafe_unexpected.len(), 0);
        assert!(verify.unexpected.contains(&"game.log".to_string()));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
