
    #[cfg(windows)]
    #[test]
    fn single_file_and_generated_writes_never_follow_a_junction_out_of_the_game()
    {
        // A tree copy refuses a destination that resolves outside the game
        // root. A single-file root (a root-level .asi) and a generated file
        // (patches, modloader.ini) must refuse it too: writing through a
        // junction puts the file outside the game, and rollback, which
        // re-checks containment, then refuses the journal forever.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-junction-escape-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game_root = root.join("game");
        let outside = root.join("outside");
        fs::create_dir_all(&game_root).fixture("create fixture");
        fs::create_dir_all(&outside).fixture("create fixture");
        let link = game_root.join("scripts");
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&outside)
            .stdout(std::process::Stdio::null())
            .status()
            .fixture("run mklink");
        assert!(status.success(), "create the junction fixture");
        let source = root.join("source").join("spreadfix.asi");
        fs::create_dir_all(source.parent().fixture("parent")).fixture("create fixture");
        fs::write(&source, b"asi").fixture("write fixture");
        let state = game_root.join(".sa-mod-manager");
        let backup_root = state.join("backups").join("tx");
        fs::create_dir_all(&backup_root).fixture("create fixture");
        fs::create_dir_all(state.join("journals")).fixture("create fixture");
        let mut journal =
            fs::File::create(state.join("journals").join("tx.journal")).fixture("create journal");
        let mut context = CopyJournalContext {
            game_root: &game_root,
            backup_root: &backup_root,
            journal: &mut journal,
        };

        let single = apply_copy_tree_with_journal(&source, &link, &mut context)
            .expect_err("a single-file root through a junction is refused")
            .to_string();
        assert!(single.contains("escapes game root"), "{single}");
        let generated =
            apply_generated_bytes_with_journal(b"[x]\n", &link.join("generated.ini"), &mut context)
                .expect_err("a generated file through a junction is refused")
                .to_string();
        assert!(generated.contains("escapes game root"), "{generated}");
        assert_eq!(
            fs::read_dir(&outside).fixture("read outside").count(),
            0,
            "nothing is written outside the game root"
        );
        drop(journal);
        fs::remove_dir(&link).fixture("remove the junction itself");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
