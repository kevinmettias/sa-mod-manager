
    #[test]
    fn an_unquoted_oiv_and_a_drag_into_an_opened_archive_are_not_copies()
    {
        let root: PathBuf = env::temp_dir().join(format!(
            "sa-mod-manager-oiv-archive-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
        let package = root.join("oiv.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    r#"Just put Example.oiv into the tool.
Open resident.rpf located in \pc\audio\Sfx
Drag & drop contents of the Sounds folder into the archive.
"#,
                ),
                ("Example.oiv", "oiv"),
                ("Sounds/x.wav", "wav"),
            ],
        );
        let report = analyze_package(&package, &root).expect("analyze package");
        assert!(
            report.readme_instructions.iter().all(|instruction| {
                instruction.action != ReadmeAction::Copy
                    || instruction.target.as_deref() != Some(".")
                    || instruction.source.as_deref().is_none()
            }),
            "an installer and an archive insertion are not loose copies: {:?}",
            report
                .readme_instructions
                .iter()
                .map(|instruction| (instruction.source.as_deref(), instruction.target.as_deref()))
                .collect::<Vec<_>>()
        );
        crate::test_support::remove_fixture_tree(&root);
    }
