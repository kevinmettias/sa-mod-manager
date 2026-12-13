    #[cfg(windows)]
    const FILE_SHARE_READ: u32 = 0x1;

    #[cfg(windows)]
    #[test]
    fn a_failed_install_restores_earlier_files_and_leaves_no_manifest()
    {
        use std::os::windows::fs::OpenOptionsExt;
        let BootstrapFixture { root, source } = test_fixture("failure");
        fs::write(source.join("a.asi"), b"new-a").fixture("write fixture");
        fs::write(source.join("b.asi"), b"new-b").fixture("write fixture");
        fs::write(root.join("a.asi"), b"old-a").fixture("write fixture");
        fs::write(root.join("b.asi"), b"old-b").fixture("write fixture");
        // The game holds `b.asi` open without delete sharing, so it cannot be
        // replaced. (A read-only original no longer fails an install.)
        let locked = root.join("b.asi");
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(&locked)
            .fixture("the game holds the file");

        install_bootstrap(&root, "m", DryRun::Apply)
            .expect_err("writing over a held destination fails the install");

        assert_eq!(
            fs::read(root.join("a.asi")).fixture("the test fixture is created before this assertion reads it"),
            b"old-a",
            "an earlier overwritten file is restored"
        );
        assert_eq!(
            fs::read(&locked).fixture("the test fixture is created before this assertion reads it"),
            b"old-b",
            "the held original is untouched"
        );
        assert!(!state_directory(&root)
            .join("bootstrap-installs")
            .join("m.json")
            .exists());
        assert!(!state_directory(&root)
            .join("bootstrap-backups")
            .join("m")
            .exists());
        for entry in fs::read_dir(&root).fixture("the test fixture is created before this assertion reads it").flatten()
        {
            let name = entry.file_name().to_string_lossy().to_string();
            assert!(
                !name.contains(".sa-tmp") && !name.contains(".staging-"),
                "staging file left behind: {name}"
            );
        }
        drop(held);
        remove_fixture_tree(&root);
    }

    #[test]
    fn a_second_provider_must_wait_for_the_recorded_owner_to_be_uninstalled()
    {
        let BootstrapFixture { root, source } = test_fixture("ownership");
        fs::write(source.join("loader.asi"), b"first").fixture("write fixture");
        install_bootstrap(&root, "m", DryRun::Apply).fixture("install first provider");

        let source_two = root.join("source2");
        fs::create_dir_all(&source_two).fixture("create fixture");
        fs::write(source_two.join("loader.asi"), b"second").fixture("write fixture");
        let state = state_directory(&root);
        fs::create_dir_all(state.join("mods").join("m2")).fixture("create fixture");
        let config = serde_json::json!({
            "version": 1,
            "id": "m2",
            "package": "x",
            "source_root": source_two.display().to_string(),
            "enabled": true,
            "install_roots": [{
                "source": ".",
                "target": ".",
                "kind": "bootstrap",
                "enabled": true,
                "optional": false
            }]
        });
        fs::write(state.join("mods").join("m2").join("mod.json"), config.to_string())
            .fixture("write fixture");

        let error = install_bootstrap(&root, "m2", DryRun::Apply)
            .expect_err("the recorded owner must be uninstalled first");
        assert!(
            error.to_string().contains("owned by bootstrap install `m`"),
            "{error}"
        );
        assert_eq!(fs::read(root.join("loader.asi")).fixture("read"), b"first");

        uninstall_bootstrap(&root, "m", DryRun::Apply).fixture("uninstall first provider");
        install_bootstrap(&root, "m2", DryRun::Apply).fixture("install second provider");
        assert_eq!(fs::read(root.join("loader.asi")).fixture("read"), b"second");
        uninstall_bootstrap(&root, "m2", DryRun::Apply).fixture("uninstall second provider");
        remove_fixture_tree(&root);
    }

    #[test]
    fn a_bootstrap_install_never_writes_the_managers_own_state()
    {
        // A bootstrap root at the game root installs every file under it. A
        // package zipped from a whole game folder carries `.sa-mod-manager`,
        // and the install wrote it over the manager's own records.
        let BootstrapFixture { root, source } = test_fixture("manager-state");
        fs::write(source.join("loader.asi"), b"loader").fixture("write fixture");
        fs::create_dir_all(source.join(".sa-mod-manager")).fixture("create fixture");
        fs::write(source.join(".sa-mod-manager").join("active-profile"), b"evil\n").fixture("a stray state file");
        let marker = state_directory(&root).join("active-profile");
        fs::write(&marker, b"default\n").fixture("select the profile");

        install_bootstrap(&root, "m", DryRun::Apply).fixture("install");

        assert_eq!(fs::read(root.join("loader.asi")).fixture("read the loader"), b"loader");
        assert_eq!(fs::read(&marker).fixture("read the marker"), b"default\n", "the manager's state is untouched");
        remove_fixture_tree(&root);
    }

    #[test]
    fn a_read_only_game_file_is_replaced_and_given_back_read_only()
    {
        // Files copied from a game disc keep the read-only attribute, and the
        // ASI loader replaces one of them (`vorbisFile.dll`). Windows refuses
        // to rename over a read-only file, so `bootstrap-install` failed with
        // "Access is denied"; a run already clears the attribute to replace a
        // file and gives it back when it restores the original.
        let BootstrapFixture { root, source } = test_fixture("read-only-destination");
        fs::write(source.join("d3d9.dll"), b"new").fixture("write fixture");
        let dest = root.join("d3d9.dll");
        fs::write(&dest, b"original").fixture("write fixture");
        let mut permissions = fs::metadata(&dest).fixture("read fixture").permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&dest, permissions).fixture("mark the original read-only");

        install_bootstrap(&root, "m", DryRun::Apply).fixture("install over the read-only original");
        assert_eq!(fs::read(&dest).fixture("read dest"), b"new");
        uninstall_bootstrap(&root, "m", DryRun::Apply).fixture("uninstall");

        assert_eq!(fs::read(&dest).fixture("read restored"), b"original");
        assert!(fs::metadata(&dest).fixture("stat").permissions().readonly(), "the original is read-only again");
        sa_mod_manager_file_system::clear_read_only(&dest).fixture("let the fixture go");
        remove_fixture_tree(&root);
    }

    fn test_fixture(name: &str) -> BootstrapFixture
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-bootstrap-install-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("source")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let source = root.join("source");
        let state = state_directory(&root);
        fs::create_dir_all(state.join("mods").join("m")).fixture("create fixture");
        fs::write(
            state.join("mods").join("m").join("mod.json"),
            format!(
                r#"{{"version":1,"id":"m","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":".","target":".","kind":"bootstrap","enabled":true,"optional":false}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        return BootstrapFixture { root, source };
    }
