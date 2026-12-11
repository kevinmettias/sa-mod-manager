
    #[test]
    fn openiv_assembly_is_recognized()
    {
        let entries = vec![
            PackageEntry {
                path: "assembly.xml".to_string(),
                size: 1,
                is_dir: false,
            },
            PackageEntry {
                path: "content/vehicle.wdr".to_string(),
                size: 1,
                is_dir: false,
            },
        ];
        assert!(openiv_package(&entries));
        assert!(!openiv_package(&[PackageEntry {
            path: "plugins/Mod.asi".to_string(),
            size: 1,
            is_dir: false,
        }]));
    }
