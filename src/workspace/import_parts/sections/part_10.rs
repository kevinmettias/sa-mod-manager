
    #[test]
    fn an_installer_must_lack_mod_content_including_media()
    {
        // A setup payload with nothing installable stays refused.
        assert!(installer_payload(&[
            entry("Setup.exe"),
            entry("license.txt"),
        ]));
        // A bundled game executable beside audio content is a mod package, not
        // an installer.
        assert!(!installer_payload(&[
            entry("to SA folder/gta_sa.exe"),
            entry("to modloader/Sounds/bank_001.wav"),
        ]));
        assert!(!installer_payload(&[
            entry("Setup.exe"),
            entry("data/vehicle.dds"),
        ]));
    }
