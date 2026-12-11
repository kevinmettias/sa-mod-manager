
    #[test]
    fn duplicate_bootstrap_files_are_reported_once_per_provider()
    {
        let per_mod = vec![
            (
                "sa_essentials_pack".to_string(),
                vec![
                    "vorbisFile.dll".to_string(),
                    "vorbisHooked.dll".to_string(),
                ],
            ),
            (
                "silents_asi_loader_13".to_string(),
                vec![
                    "VORBISFILE.DLL".to_string(),
                    "vorbisHooked.dll".to_string(),
                ],
            ),
            ("solo".to_string(), vec!["d3d9.dll".to_string()]),
        ];
        let mut collisions = bootstrap_collisions_from(&per_mod);
        assert_eq!(collisions.len(), SAMPLE_FILE_COUNT, "a single-provider file is not a collision");
        assert_eq!(collisions[0].target, "vorbisFile.dll");
        assert_eq!(
            collisions[0].providers,
            vec![
                "sa_essentials_pack".to_string(),
                "silents_asi_loader_13".to_string()
            ],
            "providers stay in load order and are not repeated"
        );
        assert_eq!(collisions[1].target, "vorbisHooked.dll");

        let mut choices = BTreeMap::new();
        choices.insert(
            "vorbisfile.dll".to_string(),
            "SILENTS_ASI_LOADER_13".to_string(),
        );
        apply_bootstrap_choices(&mut collisions, &choices);
        assert_eq!(
            collisions[0].chosen.as_deref(),
            Some("silents_asi_loader_13"),
            "the recorded provider is canonicalized"
        );
        assert_eq!(collisions[1].chosen, None, "an unchecked file stays undecided");
    }
