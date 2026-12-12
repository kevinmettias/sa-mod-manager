
    #[test]
    fn installer_only_payload_is_refused_but_installer_plus_mod_content_is_not()
    {
        let entry = |path: &str| PackageEntry {
            path: path.to_string(),
            size: 0,
            is_dir: false,
        };
        assert!(is_installer_payload(&[
            entry("10034-dyrki-ot-pul.exe"),
            entry("10034-dyrki-ot-pul.mmrc"),
        ]));
        assert!(!is_installer_payload(&[
            entry("setup.exe"),
            entry("Readme (or die).txt"),
            entry("mod/CLEO/script.cs"),
        ]));
        assert!(!is_installer_payload(&[entry("modloader/Example/a.dff")]));
    }
