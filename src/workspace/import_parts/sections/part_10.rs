
    #[test]
    fn an_installer_must_lack_mod_content_including_media()
    {
        // A setup payload with nothing installable stays refused.
        assert!(is_installer_payload(&[
            fixture_entry("Setup.exe"),
            fixture_entry("license.txt"),
        ]));
        // A bundled game executable beside audio content is a mod package, not
        // an installer.
        assert!(!is_installer_payload(&[
            fixture_entry("to SA folder/gta_sa.exe"),
            fixture_entry("to modloader/Sounds/bank_001.wav"),
        ]));
        assert!(!is_installer_payload(&[
            fixture_entry("Setup.exe"),
            fixture_entry("data/vehicle.dds"),
        ]));
    }
