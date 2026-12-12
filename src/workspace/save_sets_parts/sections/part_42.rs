    #[test]
    fn a_save_set_manifest_cannot_name_a_file_outside_its_root()
    {
        // A manifest path was refused only when absolute or holding `..`. On
        // Windows a path from the drive root (`\Users\...`) or naming a
        // drive (`D:x`) is neither, and joining it onto the save root
        // replaced the root, so a restore wrote the file wherever it named.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-set-escape-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let save_root = root.join("saves");
        let object = root.join("object");
        let outside = root.join("outside.txt");
        fs::create_dir_all(&save_root).fixture("create fixture");
        fs::write(&object, b"payload").fixture("write fixture");
        let text = outside.display().to_string();
        let escaping = match text.find(':')
        {
            // The same file, named from the drive root without its drive.
            Some(colon) if cfg!(windows) => text[colon + 1..].to_string(),
            _ => "../outside.txt".to_string(),
        };
        let manifest = SaveRootManifest {
            label: "crafted".to_string(),
            files: vec![SaveFileManifest {
                path: escaping.clone(),
                sha256: sha256_file(&object).fixture("hash"),
                // literal: allow: the fixture value is the specimen under judgment
                bytes: 7,
            }],
            // literal: allow: the fixture value is the specimen under judgment
            total_bytes: 7,
        };

        let result = replace_root_from_sources(&save_root, &manifest, |_| object.clone());
        assert!(result.is_err(), "{escaping} is refused");
        assert!(!outside.exists(), "nothing is written outside the save root");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
