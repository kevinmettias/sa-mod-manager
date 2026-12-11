
    #[test]
    fn a_double_encoded_path_is_recovered_when_the_real_file_exists()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-lossy-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let real = root.join("Anima\u{00e7}\u{00e3}o de Ferimento.rar");
        fs::write(&real, b"archive").expect("write fixture");
        let cedilla = real.display()
            .to_string()
            .replace('\u{00e7}', "\u{00c3}\u{00a7}");
        let repaired = cedilla.replace('\u{00e3}', "\u{00c3}\u{00a3}");
        let mojibake = PathBuf::from(repaired);
        assert!(!mojibake.exists());
        assert_eq!(repair_lossy_path(&mojibake), Some(real.clone()));
        assert_eq!(
            repair_lossy_path(&real),
            None,
            "a correct path is never rewritten"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }
