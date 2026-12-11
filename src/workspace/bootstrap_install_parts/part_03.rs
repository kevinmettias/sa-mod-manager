
#[cfg(test)]
mod tests
{
    use super::*;
    use crate::test_support::remove_fixture_tree;
    use std::env;


    /// Fixture paths handed back by `fixture`.
    struct BootstrapFixture
    {
        root: PathBuf,
        source: PathBuf,
    }

    fn fixture(name: &str) -> BootstrapFixture
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-bootstrap-install-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("source")).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("source");
        let state = state_directory(&root);
        fs::create_dir_all(state.join("mods").join("m")).expect("create fixture");
        fs::write(
            state.join("mods").join("m").join("mod.json"),
            format!(
                r#"{{"version":1,"id":"m","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":".","target":".","kind":"bootstrap","enabled":true,"optional":false}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
        return BootstrapFixture { root, source };
    }

    #[test]
    fn installs_and_uninstalls_a_new_runtime_file()
    {
        let BootstrapFixture { root, source } = fixture("new");
        fs::write(source.join("loader.asi"), b"loader").expect("write fixture");
        let install = install_bootstrap(&root, "m", DryRun::Apply).expect("install");
        assert_eq!(install.actions.len(), 1);
        assert_eq!(install.actions[0].action, "copied");
        assert_eq!(fs::read(root.join("loader.asi")).expect("read dest"), b"loader");
        assert!(state_directory(&root)
            .join("bootstrap-installs")
            .join("m.json")
            .is_file());

        let uninstall = uninstall_bootstrap(&root, "m", DryRun::Apply).expect("uninstall");
        assert_eq!(uninstall.actions[0].action, "removed");
        assert!(!root.join("loader.asi").exists());
        assert!(!state_directory(&root)
            .join("bootstrap-installs")
            .join("m.json")
            .exists());
        remove_fixture_tree(&root);
    }

    #[test]
    fn restores_an_overwritten_destination()
    {
        let BootstrapFixture { root, source } = fixture("restore");
        fs::write(source.join("d3d9.dll"), b"new").expect("write fixture");
        fs::write(root.join("d3d9.dll"), b"original").expect("write fixture");
        let install = install_bootstrap(&root, "m", DryRun::Apply).expect("install");
        assert_eq!(install.actions[0].action, "overwritten");
        assert!(install.actions[0].backup.is_some());
        assert_eq!(fs::read(root.join("d3d9.dll")).expect("read dest"), b"new");

        let uninstall = uninstall_bootstrap(&root, "m", DryRun::Apply).expect("uninstall");
        assert_eq!(uninstall.actions[0].action, "restored");
        assert_eq!(
            fs::read(root.join("d3d9.dll")).expect("read restored"),
            b"original"
        );
        remove_fixture_tree(&root);
    }

    #[test]
    fn a_read_only_source_file_can_still_be_uninstalled()
    {
        // Archives (7z, rar) and copied folders can carry the read-only
        // attribute. Deploying such a file must not leave a destination the
        // manager can no longer remove or restore its original over.
        let BootstrapFixture { root, source } = fixture("read-only-source");
        fs::write(source.join("loader.asi"), b"loader").expect("write fixture");
        fs::write(source.join("d3d9.dll"), b"new").expect("write fixture");
        fs::write(root.join("d3d9.dll"), b"original").expect("write fixture");
        for name in ["loader.asi", "d3d9.dll"]
        {
            let path = source.join(name);
            let mut permissions = fs::metadata(&path).expect("read fixture").permissions();
            permissions.set_readonly(true);
            fs::set_permissions(&path, permissions).expect("mark fixture read-only");
        }

        install_bootstrap(&root, "m", DryRun::Apply).expect("install");
        assert_eq!(fs::read(root.join("loader.asi")).expect("read dest"), b"loader");
        let uninstall = uninstall_bootstrap(&root, "m", DryRun::Apply)
            .expect("the manager can undo its own deployment of a read-only source");

        assert!(!root.join("loader.asi").exists(), "the new file is removed");
        assert_eq!(
            fs::read(root.join("d3d9.dll")).expect("read restored"),
            b"original",
            "the overwritten original is restored"
        );
        assert_eq!(uninstall.actions.len(), SAMPLE_ACTION_COUNT);
        remove_fixture_tree(&root);
    }

    #[test]
    fn refuses_to_remove_a_file_changed_after_install()
    {
        let BootstrapFixture { root, source } = fixture("changed");
        fs::write(source.join("loader.asi"), b"loader").expect("write fixture");
        install_bootstrap(&root, "m", DryRun::Apply).expect("install");
        fs::write(root.join("loader.asi"), b"tampered").expect("write fixture");
        let error = uninstall_bootstrap(&root, "m", DryRun::Apply).expect_err("changed file");
        assert!(error.to_string().contains("changed since the install"));
        assert_eq!(
            fs::read(root.join("loader.asi")).expect("read tampered"),
            b"tampered"
        );
        remove_fixture_tree(&root);
    }

    #[test]
    fn skips_the_game_executable_and_keeps_identical_files()
    {
        let BootstrapFixture { root, source } = fixture("identical");
        fs::write(source.join("gta_sa.exe"), b"bundled exe").expect("write fixture");
        fs::write(source.join("loader.asi"), b"loader").expect("write fixture");
        fs::write(root.join("loader.asi"), b"loader").expect("write fixture");
        let install = install_bootstrap(&root, "m", DryRun::Apply).expect("install");
        assert_eq!(install.skipped.len(), 1, "the game executable is skipped");
        assert_eq!(install.actions.len(), 1);
        assert_eq!(install.actions[0].action, "unchanged");
        assert_eq!(fs::read(root.join("gta_sa.exe")).expect("read exe"), b"exe");

        uninstall_bootstrap(&root, "m", DryRun::Apply).expect("uninstall");
        assert_eq!(
            fs::read(root.join("loader.asi")).expect("read unchanged"),
            b"loader"
        );
        remove_fixture_tree(&root);
    }

    #[test]
    fn an_interrupted_install_is_recoverable_and_leaves_unapplied_files_alone()
    {
        let BootstrapFixture { root, source } = fixture("interrupted");
        fs::write(source.join("a.asi"), b"new-a").expect("write fixture");
        fs::write(source.join("d3d9.dll"), b"new-d3d").expect("write fixture");
        fs::write(root.join("d3d9.dll"), b"original").expect("write fixture");
        let state = state_directory(&root);
        // Simulate a crash: the overwrite landed and its backup exists, while
        // the new file was never copied.
        fs::write(root.join("d3d9.dll"), b"new-d3d").expect("write fixture");
        let backup = state.join("bootstrap-backups").join("m").join("1-d3d9.dll");
        fs::create_dir_all(backup.parent().expect("parent")).expect("create fixture");
        fs::write(&backup, b"original").expect("write fixture");
        let manifest = BootstrapManifest {
            version: 1,
            mod_id: "m".to_string(),
            installed_unix: unix_now(),
            in_progress: true,
            files: vec![
                BootstrapManifestFile {
                    destination: root.join("d3d9.dll").display().to_string(),
                    action: "overwritten".to_string(),
                    backup: Some(
                        "bootstrap-backups/m/1-d3d9.dll".to_string(),
                    ),
                    sha256: Some(sha256_file(&source.join("d3d9.dll")).expect("hash")),
                },
                BootstrapManifestFile {
                    destination: root.join("a.asi").display().to_string(),
                    action: "copied".to_string(),
                    backup: None,
                    sha256: Some(sha256_file(&source.join("a.asi")).expect("hash")),
                },
            ],
        };
        write_manifest(
            &state.join("bootstrap-installs").join("m.json"),
            manifest,
        )
        .expect("write manifest");
        let statuses = collect_bootstrap_installs(&root);
        assert!(statuses[0].in_progress);

        let uninstall = uninstall_bootstrap(&root, "m", DryRun::Apply).expect("recover");
        assert_eq!(uninstall.actions[0].action, "restored");
        assert_eq!(uninstall.actions[1].action, "unchanged");
        assert_eq!(
            fs::read(root.join("d3d9.dll")).expect("read restored"),
            b"original"
        );
        assert!(!root.join("a.asi").exists());
        assert!(!state.join("bootstrap-installs").join("m.json").exists());
        remove_fixture_tree(&root);
    }

    #[test]
    fn an_interrupted_install_refuses_a_file_changed_since_it_was_written()
    {
        let BootstrapFixture { root, source } = fixture("interrupted-changed");
        fs::write(source.join("a.asi"), b"new-a").expect("write fixture");
        fs::write(root.join("a.asi"), b"tampered").expect("write fixture");
        let state = state_directory(&root);
        let manifest = BootstrapManifest {
            version: 1,
            mod_id: "m".to_string(),
            installed_unix: unix_now(),
            in_progress: true,
            files: vec![BootstrapManifestFile {
                destination: root.join("a.asi").display().to_string(),
                action: "copied".to_string(),
                backup: None,
                sha256: Some(sha256_file(&source.join("a.asi")).expect("hash")),
            }],
        };
        write_manifest(
            &state.join("bootstrap-installs").join("m.json"),
            manifest,
        )
        .expect("write manifest");
        let error = uninstall_bootstrap(&root, "m", DryRun::Apply).expect_err("tampered file");
        assert!(error.to_string().contains("changed since the install"));
        assert_eq!(fs::read(root.join("a.asi")).expect("read"), b"tampered");
        assert!(state.join("bootstrap-installs").join("m.json").exists());
        remove_fixture_tree(&root);
    }

    #[test]
    fn an_interrupted_uninstall_is_finished_by_a_rerun()
    {
        let BootstrapFixture { root, source } = fixture("uninstall-resume");
        fs::write(source.join("a.asi"), b"new-a").expect("write fixture");
        fs::write(source.join("b.asi"), b"new-b").expect("write fixture");
        fs::write(root.join("a.asi"), b"old-a").expect("write fixture");
        fs::write(root.join("b.asi"), b"old-b").expect("write fixture");
        install_bootstrap(&root, "m", DryRun::Apply).expect("install");

        // A file that changed since the install stops the uninstall partway;
        // the record stays so the rest can be finished.
        fs::write(root.join("b.asi"), b"tampered").expect("write fixture");
        uninstall_bootstrap(&root, "m", DryRun::Apply).expect_err("tampered file refuses");
        let state = state_directory(&root);
        let manifest_path = state.join("bootstrap-installs").join("m.json");
        let manifest: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(&manifest_path).expect("read manifest"),
        )
        .expect("parse manifest");
        assert_eq!(manifest["in_progress"], serde_json::json!(true));

        // Resolve the tampered file and rerun: the already-restored file is
        // left alone and the remaining one is restored.
        fs::write(root.join("b.asi"), b"new-b").expect("write fixture");
        uninstall_bootstrap(&root, "m", DryRun::Apply).expect("finish uninstall");
        assert_eq!(fs::read(root.join("a.asi")).expect("read"), b"old-a");
        assert_eq!(fs::read(root.join("b.asi")).expect("read"), b"old-b");
        assert!(!manifest_path.exists());
        assert!(!state.join("bootstrap-backups").join("m").exists());
        remove_fixture_tree(&root);
    }

    #[test]
    fn status_reports_unchanged_changed_and_missing_files()
    {
        let BootstrapFixture { root, source } = fixture("status");
        fs::write(source.join("loader.asi"), b"loader").expect("write fixture");
        install_bootstrap(&root, "m", DryRun::Apply).expect("install");
        let statuses = collect_bootstrap_installs(&root);
        assert_eq!(statuses.len(), 1);
        assert!(!statuses[0].in_progress);
        assert_eq!(statuses[0].changed, 0);
        assert_eq!(statuses[0].missing, 0);

        fs::write(root.join("loader.asi"), b"tampered").expect("write fixture");
        let statuses = collect_bootstrap_installs(&root);
        assert_eq!(statuses[0].changed, 1);

        fs::remove_file(root.join("loader.asi")).expect("remove fixture");
        let statuses = collect_bootstrap_installs(&root);
        assert_eq!(statuses[0].missing, 1);
        remove_fixture_tree(&root);
    }

    #[test]
    fn a_failed_install_restores_earlier_files_and_leaves_no_manifest()
    {
        let BootstrapFixture { root, source } = fixture("failure");
        fs::write(source.join("a.asi"), b"new-a").expect("write fixture");
        fs::write(source.join("b.asi"), b"new-b").expect("write fixture");
        fs::write(root.join("a.asi"), b"old-a").expect("write fixture");
        fs::write(root.join("b.asi"), b"old-b").expect("write fixture");
        let locked = root.join("b.asi");
        let mut permissions = fs::metadata(&locked)
            .expect("the test fixture is created before this assertion reads it")
            .permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&locked, permissions).expect("the test fixture is created before this assertion reads it");

        install_bootstrap(&root, "m", DryRun::Apply)
            .expect_err("writing over a read-only destination fails the install");

        assert_eq!(
            fs::read(root.join("a.asi")).expect("the test fixture is created before this assertion reads it"),
            b"old-a",
            "an earlier overwritten file is restored"
        );
        assert_eq!(
            fs::read(&locked).expect("the test fixture is created before this assertion reads it"),
            b"old-b",
            "the read-only original is untouched"
        );
        assert!(!state_directory(&root)
            .join("bootstrap-installs")
            .join("m.json")
            .exists());
        assert!(!state_directory(&root)
            .join("bootstrap-backups")
            .join("m")
            .exists());
        for entry in fs::read_dir(&root).expect("the test fixture is created before this assertion reads it").flatten()
        {
            let name = entry.file_name().to_string_lossy().to_string();
            assert!(
                !name.contains(".sa-tmp") && !name.contains(".staging-"),
                "staging file left behind: {name}"
            );
        }
        remove_fixture_tree(&root);
    }

    #[test]
    fn a_second_provider_must_wait_for_the_recorded_owner_to_be_uninstalled()
    {
        let BootstrapFixture { root, source } = fixture("ownership");
        fs::write(source.join("loader.asi"), b"first").expect("write fixture");
        install_bootstrap(&root, "m", DryRun::Apply).expect("install first provider");

        let source_two = root.join("source2");
        fs::create_dir_all(&source_two).expect("create fixture");
        fs::write(source_two.join("loader.asi"), b"second").expect("write fixture");
        let state = state_directory(&root);
        fs::create_dir_all(state.join("mods").join("m2")).expect("create fixture");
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
            .expect("write fixture");

        let error = install_bootstrap(&root, "m2", DryRun::Apply)
            .expect_err("the recorded owner must be uninstalled first");
        assert!(
            error.to_string().contains("owned by bootstrap install `m`"),
            "{error}"
        );
        assert_eq!(fs::read(root.join("loader.asi")).expect("read"), b"first");

        uninstall_bootstrap(&root, "m", DryRun::Apply).expect("uninstall first provider");
        install_bootstrap(&root, "m2", DryRun::Apply).expect("install second provider");
        assert_eq!(fs::read(root.join("loader.asi")).expect("read"), b"second");
        uninstall_bootstrap(&root, "m2", DryRun::Apply).expect("uninstall second provider");
        remove_fixture_tree(&root);
    }
}
