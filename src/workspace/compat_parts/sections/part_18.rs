
    #[test]
    fn update_overlay_shadows_base_paths()
    {
        let targets: BTreeSet<String> = [
            "common/data/x.dat",
            "update/common/data/x.dat",
            "pc/models/y.wdr",
        ]
        .into_iter()
        .map(str::to_string)
        .collect();
        assert_eq!(
            layered_overlay_conflicts(&targets),
            vec!["update/common/data/x.dat".to_string()]
        );
    }
