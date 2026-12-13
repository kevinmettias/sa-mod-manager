
    #[test]
    fn a_failed_copy_rolls_back_the_files_already_copied()
    {
        #[cfg(windows)]
        use std::os::windows::fs::OpenOptionsExt;
        let game_root = test_root("run_copy_failure_rollback");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("payload")).fixture("the test fixture is created before this assertion reads it");
        fs::write(source.join("payload").join("a.txt"), b"new-a").fixture("the test fixture is created before this assertion reads it");
        fs::write(source.join("payload").join("b.txt"), b"new-b").fixture("the test fixture is created before this assertion reads it");
        let destination = game_root.join("modloader").join("m");
        fs::create_dir_all(&destination).fixture("the test fixture is created before this assertion reads it");
        fs::write(destination.join("a.txt"), b"old-a").fixture("the test fixture is created before this assertion reads it");
        fs::write(destination.join("b.txt"), b"old-b").fixture("the test fixture is created before this assertion reads it");
        // A file another process holds open without sharing (a running game
        // or tool) cannot be replaced, so the copy fails after `a.txt`.
        let lock = {
            let locked = destination.join("b.txt");
            fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&locked)
                .fixture("hold the original open without sharing")
        };

        let config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("m")
            .join("mod.json");
        write_test_mod_config(
            &config,
            "m",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/m",
            },
        );
        write_profile_entries(
            &game_root,
            &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );

        let error = materialize_profile_for_run(&game_root, "default")
            .expect_err("writing over a locked destination fails the run")
            .to_string();
        drop(lock);
        assert!(
            !error.contains("preflight"),
            "the run reached the copy stage: {error}"
        );
        let journals = game_root.join(".sa-mod-manager").join("journals");
        let attempted = fs::read_dir(&journals)
            .fixture("the test fixture is created before this assertion reads it")
            .flatten()
            .filter_map(|entry| fs::read_to_string(entry.path()).ok())
            .any(|text| text.contains("a.txt"));
        assert!(attempted, "the journal records the attempted copy");

        assert_eq!(
            fs::read(destination.join("a.txt")).fixture("the test fixture is created before this assertion reads it"),
            b"old-a",
            "an earlier copied file is restored by the rollback"
        );
        assert_eq!(
            fs::read(destination.join("b.txt")).fixture("the test fixture is created before this assertion reads it"),
            b"old-b",
            "the locked original is untouched"
        );
        for entry in fs::read_dir(&destination).fixture("the test fixture is created before this assertion reads it").flatten()
        {
            let name = entry.file_name().to_string_lossy().to_string();
            assert!(!name.ends_with(".sa-tmp"), "staged copy left behind: {name}");
        }

        remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_run_copies_install_roots_in_their_configured_order()
    {
        // The planner orders an overlay (a chosen variant beside the full tree)
        // after the tree it overlays, and mod.json keeps that order. A run
        // must copy roots in that order rather than re-sort them by source
        // name: `Alt` sorts before `Base`, so a name sort makes the base win.
        let game_root = test_root("run_root_order");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("Base")).fixture("create fixture");
        fs::create_dir_all(source.join("Alt")).fixture("create fixture");
        fs::write(source.join("Base").join("a.txd"), b"base").fixture("write fixture");
        fs::write(source.join("Base").join("b.txd"), b"base").fixture("write fixture");
        fs::write(source.join("Alt").join("a.txd"), b"alt").fixture("write fixture");
        let config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("m")
            .join("mod.json");
        fs::create_dir_all(config.parent().fixture("config has a parent")).fixture("create fixture");
        let text = serde_json::json!({
            "version": 1,
            "id": "m",
            "package": source.display().to_string(),
            "source_root": source.display().to_string(),
            "enabled": true,
            "install_roots": [
                {"source": "Base", "target": "modloader/m", "kind": "modloader", "enabled": true},
                {"source": "Alt", "target": "modloader/m", "kind": "modloader", "enabled": true}
            ]
        });
        fs::write(&config, text.to_string()).fixture("write fixture");
        write_profile_entries(
            &game_root,
            &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );

        materialize_profile_for_run(&game_root, "default").fixture("materialize the profile");

        let deployed = game_root.join("modloader").join("m");
        assert_eq!(
            fs::read(deployed.join("a.txd")).fixture("read overlaid file"),
            b"alt",
            "the later root (the overlay) wins the shared file"
        );
        assert_eq!(fs::read(deployed.join("b.txd")).fixture("read base file"), b"base");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

#[test]
    fn a_winner_rule_never_drops_a_file_its_winner_does_not_provide()
    {
        // `modloader/shared/*.dat -> b` decides which copy of a .dat both
        // mods provide. It suppressed every other mod's copy of any matching
        // file, so `only_a.dat`, which `b` does not have, was installed by
        // nobody.
        let game_root = test_root("run_winner_scope");
        let mut entries = Vec::new();
        for (id, load_order, files) in [
            ("a", FIRST_LOAD_ORDER, vec![("x.dat", "from a"), ("only_a.dat", "only a")]),
            ("b", SECOND_LOAD_ORDER, vec![("x.dat", "from b")]),
        ]
        {
            let source = game_root.join("sources").join(id);
            for (name, text) in files
            {
                fs::create_dir_all(source.join("payload")).fixture("create fixture");
                fs::write(source.join("payload").join(name), text).fixture("write fixture");
            }
            let config = game_root
                .join(".sa-mod-manager")
                .join("mods")
                .join(id)
                .join("mod.json");
            write_test_mod_config(
                &config,
                id,
                &source,
                TestModConfigRoot {
                    source: "payload",
                    target: "modloader/shared",
                },
            );
            let test_profile_entry_value_2 = test_profile_entry(id, TestModState::Enabled, load_order, &config);
            entries.push(test_profile_entry_value_2);
        }
        // b loads last, so load order alone would also pick b for x.dat; put
        // a last to show the rule, not the order, decides the shared file.
        entries[0].load_order = THIRD_LOAD_ORDER;
        let mut extra = BTreeMap::new();
        extra.insert(
            "winners".to_string(),
            serde_json::json!({"modloader/shared/*.dat": "b"}),
        );
        let profile = ProfileJson {
            name: "default".to_string(),
            mods: entries,
            extra,
            ..Default::default()
        };
        write_profile_json_file(
            &game_root.join(".sa-mod-manager").join("profiles").join("default.json"),
            &game_root,
            &profile,
        )
        .fixture("write profile");

        materialize_profile_for_run(&game_root, "default").fixture("run");

        let shared = game_root.join("modloader").join("shared");
        assert_eq!(fs::read_to_string(shared.join("x.dat")).fixture("read"), "from b");
        assert_eq!(
            fs::read_to_string(shared.join("only_a.dat")).fixture("a's file its winner lacks is installed"),
            "only a"
        );
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    /// How the left-out mod `b` is absent: disabled, or removed entirely.
    const LEFT_OUT_WINNER_CASES: [(&str, Option<TestModState>); 2] =
        [("disabled", Some(TestModState::Disabled)), ("removed", None)];

    #[test]
    fn a_winner_rule_naming_a_mod_the_run_leaves_out_decides_nothing()
    {
        // The run only knew the files of the mods it deploys, and a claimed
        // winner it did not know counted as providing everything: with `b`
        // disabled or removed, `a`'s copy of x.dat was suppressed and nobody
        // installed it, while preflight said load order would decide.
        for (label, b_state) in LEFT_OUT_WINNER_CASES
        {
            let game_root = test_root(&format!("run_winner_left_out_{label}"));
            let mut entries = Vec::new();
            for (id, load_order, state) in winner_entries(b_state)
            {
                let source = game_root.join("sources").join(id);
                fs::create_dir_all(source.join("payload")).fixture("create fixture");
                fs::write(source.join("payload").join("x.dat"), format!("from {id}"))
                    .fixture("write fixture");
                let config = game_root
                    .join(".sa-mod-manager")
                    .join("mods")
                    .join(id)
                    .join("mod.json");
                write_test_mod_config(
                    &config,
                    id,
                    &source,
                    TestModConfigRoot {
                        source: "payload",
                        target: "modloader/shared",
                    },
                );
                if let Some(state) = state
                {
                    let test_profile_entry_value = test_profile_entry(id, state, load_order, &config);
                    entries.push(test_profile_entry_value);
                }
            }
            let mut extra = BTreeMap::new();
            extra.insert(
                "winners".to_string(),
                serde_json::json!({"modloader/shared/*.dat": "b"}),
            );
            let profile = ProfileJson {
                name: "default".to_string(),
                mods: entries,
                extra,
                ..Default::default()
            };
            write_profile_json_file(
                &game_root.join(".sa-mod-manager").join("profiles").join("default.json"),
                &game_root,
                &profile,
            )
            .fixture("write profile");

            materialize_profile_for_run(&game_root, "default").fixture("run");

            assert_eq!(
                fs::read_to_string(game_root.join("modloader").join("shared").join("x.dat"))
                    // a panic here is the test's failure signal, and a failed assertion has no caller to recover
                    .unwrap_or_else(|_| panic!("x.dat is installed with b {label}")),
                "from a"
            );
            remove_directory_if_exists(&game_root).fixture("remove fixture");
        }
    }

/// How many mods the fixture profiles.
const WINNER_ENTRY_COUNT: usize = 2;

/// The two mods' entries, with `b` in the absent state the case names.
fn winner_entries(
    b_state: Option<TestModState>,
) -> [(&'static str, i32, Option<TestModState>); WINNER_ENTRY_COUNT]
{
    return [
        ("a", FIRST_LOAD_ORDER, Some(TestModState::Enabled)),
        ("b", SECOND_LOAD_ORDER, b_state),
    ];
}

    #[test]
    fn a_winner_whose_files_are_only_known_once_extracted_still_wins()
    {
        // `b` has no library copy: its package is an archive the run extracts
        // as it copies, so its files cannot be listed beforehand. The rule
        // naming it must still decide the file it provides; treating an
        // unlisted winner as providing nothing let `a` (later in load order)
        // overwrite b's copy.
        use std::io::Write;
        let game_root = test_root("run_winner_archive_package");
        let a_source = game_root.join("sources").join("a");
        fs::create_dir_all(a_source.join("payload")).fixture("create fixture");
        fs::write(a_source.join("payload").join("x.dat"), "from a").fixture("write fixture");
        let a_config = game_root.join(".sa-mod-manager").join("mods").join("a").join("mod.json");
        write_test_mod_config(
            &a_config,
            "a",
            &a_source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/shared",
            },
        );
        let archive = game_root.join("downloads").join("b.zip");
        fs::create_dir_all(archive.parent().fixture("downloads")).fixture("create fixture");
        let mut zip = zip::ZipWriter::new(fs::File::create(&archive).fixture("create archive"));
        zip.start_file("payload/x.dat", zip::write::SimpleFileOptions::default())
            .fixture("start entry");
        zip.write_all(b"from b").fixture("write entry");
        zip.finish().fixture("finish archive");
        let b_config = game_root.join(".sa-mod-manager").join("mods").join("b").join("mod.json");
        fs::create_dir_all(b_config.parent().fixture("config dir")).fixture("create fixture");
        fs::write(
            &b_config,
            serde_json::json!({
                "version": 1,
                "id": "b",
                "package": archive,
                "enabled": true,
                "install_roots": [{"source": "payload", "target": "modloader/shared", "kind": "modloader", "enabled": true}]
            })
            .to_string(),
        )
        .fixture("write fixture");
        let mut extra = BTreeMap::new();
        extra.insert("winners".to_string(), serde_json::json!({"modloader/shared/*.dat": "b"}));
        let profile = ProfileJson {
            name: "default".to_string(),
            mods: vec![
                test_profile_entry("b", TestModState::Enabled, FIRST_LOAD_ORDER, &b_config),
                test_profile_entry("a", TestModState::Enabled, SECOND_LOAD_ORDER, &a_config),
            ],
            extra,
            ..Default::default()
        };
        write_profile_json_file(
            &game_root.join(".sa-mod-manager").join("profiles").join("default.json"),
            &game_root,
            &profile,
        )
        .fixture("write profile");

        materialize_profile_for_run(&game_root, "default").fixture("run");

        assert_eq!(
            fs::read_to_string(game_root.join("modloader").join("shared").join("x.dat"))
                .fixture("x.dat is installed"),
            "from b"
        );
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn a_failure_after_the_mods_are_copied_rolls_the_run_back()
    {
        // Steps after the copies (journaling preflight overrides, the final
        // journal sync, reading launch settings) returned their error as is:
        // the game folder stayed modded and nothing said which journal undoes
        // it. Any failure once copying has begun must roll the run back.
        let game_root = test_root("run_fail_after_copy");
        single_payload_mod(&game_root, &[("a.txt", b"modded")]);
        let deployed = game_root.join("modloader").join("m").join("a.txt");
        fs::create_dir_all(deployed.parent().fixture("parent")).fixture("create fixture");
        fs::write(&deployed, b"original").fixture("write fixture");

        super::FAIL_AFTER_COPY.with(|flag| flag.set(true));
        let result = materialize_profile_for_run(&game_root, "default");
        super::FAIL_AFTER_COPY.with(|flag| flag.set(false));

        assert!(result.is_err(), "the injected failure is reported");
        assert_eq!(
            fs::read(&deployed).fixture("read"),
            b"original",
            "the game folder is restored"
        );
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn a_run_refuses_while_an_interrupted_install_awaits_recovery()
    {
        // A crashed permanent install leaves install.lock and a half-applied
        // game folder. A run over it would back up half-installed files as
        // originals, and recovering the install would then conflict with it.
        let game_root = test_root("run_over_interrupted_install");
        single_payload_mod(&game_root, &[("a.txt", b"a")]);
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx-dead.journal");
        fs::create_dir_all(journal.parent().fixture("parent")).fixture("create fixture");
        fs::write(&journal, "version=1\n").fixture("write fixture");
        fs::write(
            game_root.join(".sa-mod-manager").join("install.lock"),
            format!(
                "version=1\ntxid=tx-dead\njournal={}\npid={}\n",
                escape_value(&journal.display().to_string()),
                u32::MAX
            ),
        )
        .fixture("write the interrupted install's lock");

        let error = materialize_profile_for_run(&game_root, "default")
            .expect_err("a run waits for the interrupted install to be recovered")
            .to_string();
        assert!(error.contains("recover"), "the refusal names the way out: {error}");
        assert!(!game_root.join("modloader").join("m").exists(), "nothing was materialized");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn cleanup_keeps_a_folder_that_existed_before_the_run()
    {
        // Rollback removed every empty parent of a removed file up to the game
        // root, so a folder that was there (empty) before the run was deleted.
        let game_root = test_root("run_keeps_prior_dir");
        single_payload_mod(&game_root, &[("sub/a.txt", b"a")]);
        let prior = game_root.join("modloader").join("m").join("sub");
        fs::create_dir_all(&prior).fixture("create the folder the game already had");

        let journal = materialize_profile_for_run(&game_root, "default").fixture("run");
        assert!(prior.join("a.txt").is_file());
        crate::planning::rollback_journal(&journal, &game_root).fixture("clean up");

        assert!(!prior.join("a.txt").exists(), "the run's file is removed");
        assert!(prior.is_dir(), "a folder that existed before the run is kept");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

        /// One mod whose payload root is `payload`, deployed to `modloader/m`.
    fn single_payload_mod(game_root: &Path, files: &[(&str, &[u8])]) -> PathBuf
    {
        let source = game_root.join("sources").join("m");
        for (relative, bytes) in files
        {
            let path = source.join("payload").join(relative);
            fs::create_dir_all(path.parent().fixture("parent")).fixture("create fixture");
            fs::write(&path, bytes).fixture("write fixture");
        }
        let config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("m")
            .join("mod.json");
        write_test_mod_config(
            &config,
            "m",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/m",
            },
        );
        write_profile_entries(
            game_root,
            &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );
        return config;
    }
