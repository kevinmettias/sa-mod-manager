
#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
    use super::*;
    use crate::test_support::remove_fixture_tree;
    use std::env;


    /// Fixture paths handed back by `fixture`.
    struct BootstrapFixture
    {
        root: PathBuf,
        source: PathBuf,
    }

    #[test]
    fn installs_and_uninstalls_a_new_runtime_file()
    {
        let BootstrapFixture { root, source } = fixture("new");
        fs::write(source.join("loader.asi"), b"loader").fixture("write fixture");
        let install = install_bootstrap(&root, "m", DryRun::Apply).fixture("install");
        assert_eq!(install.actions.len(), 1);
        assert_eq!(install.actions[0].action, "copied");
        assert_eq!(fs::read(root.join("loader.asi")).fixture("read dest"), b"loader");
        assert!(state_directory(&root)
            .join("bootstrap-installs")
            .join("m.json")
            .is_file());

        let uninstall = uninstall_bootstrap(&root, "m", DryRun::Apply).fixture("uninstall");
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
        fs::write(source.join("d3d9.dll"), b"new").fixture("write fixture");
        fs::write(root.join("d3d9.dll"), b"original").fixture("write fixture");
        let install = install_bootstrap(&root, "m", DryRun::Apply).fixture("install");
        assert_eq!(install.actions[0].action, "overwritten");
        assert!(install.actions[0].backup.is_some());
        assert_eq!(fs::read(root.join("d3d9.dll")).fixture("read dest"), b"new");

        let uninstall = uninstall_bootstrap(&root, "m", DryRun::Apply).fixture("uninstall");
        assert_eq!(uninstall.actions[0].action, "restored");
        assert_eq!(
            fs::read(root.join("d3d9.dll")).fixture("read restored"),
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
        fs::write(source.join("loader.asi"), b"loader").fixture("write fixture");
        fs::write(source.join("d3d9.dll"), b"new").fixture("write fixture");
        fs::write(root.join("d3d9.dll"), b"original").fixture("write fixture");
        for name in ["loader.asi", "d3d9.dll"]
        {
            let path = source.join(name);
            let mut permissions = fs::metadata(&path).fixture("read fixture").permissions();
            permissions.set_readonly(true);
            fs::set_permissions(&path, permissions).fixture("mark fixture read-only");
        }

        install_bootstrap(&root, "m", DryRun::Apply).fixture("install");
        assert_eq!(fs::read(root.join("loader.asi")).fixture("read dest"), b"loader");
        let uninstall = uninstall_bootstrap(&root, "m", DryRun::Apply)
            .fixture("the manager can undo its own deployment of a read-only source");

        assert!(!root.join("loader.asi").exists(), "the new file is removed");
        assert_eq!(
            fs::read(root.join("d3d9.dll")).fixture("read restored"),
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
        fs::write(source.join("loader.asi"), b"loader").fixture("write fixture");
        install_bootstrap(&root, "m", DryRun::Apply).fixture("install");
        fs::write(root.join("loader.asi"), b"tampered").fixture("write fixture");
        let error = uninstall_bootstrap(&root, "m", DryRun::Apply).expect_err("changed file");
        assert!(error.to_string().contains("changed since the install"));
        assert_eq!(
            fs::read(root.join("loader.asi")).fixture("read tampered"),
            b"tampered"
        );
        remove_fixture_tree(&root);
    }

    #[test]
    fn two_files_bound_for_one_game_file_are_refused_before_anything_is_written()
    {
        // A loader proxy finds only the game root, so `x64/dinput8.dll` and
        // `x86/dinput8.dll` both land on `dinput8.dll`. The second overwrote
        // the first, the record described the first, and uninstall then
        // refused forever, with the user's own dinput8.dll left in a backup.
        let BootstrapFixture { root, source } = fixture("one-destination");
        for arch in ["x64", "x86"]
        {
            fs::create_dir_all(source.join(arch)).fixture("create fixture");
            fs::write(source.join(arch).join("dinput8.dll"), arch.as_bytes()).fixture("write fixture");
        }
        fs::write(root.join("dinput8.dll"), b"user").fixture("write fixture");

        let error = install_bootstrap(&root, "m", DryRun::Apply).expect_err("two files, one destination");

        assert!(error.to_string().contains("dinput8.dll"), "{error}");
        assert_eq!(fs::read(root.join("dinput8.dll")).fixture("read"), b"user", "nothing written");
        assert!(!state_directory(&root).join("bootstrap-installs").join("m.json").exists());
        remove_fixture_tree(&root);
    }

    #[test]
    fn every_supported_game_executable_and_launcher_is_left_alone()
    {
        // The guard that keeps a game's executable from being replaced named
        // San Andreas, GTA IV/V and older Saints Row binaries, but not the
        // Remastered or DX11 Saints Row executables or the GTA IV/V
        // launchers the manager itself launches, so a package carrying one
        // installed it over the game's own.
        let BootstrapFixture { root, source } = fixture("executables");
        for name in ["SRTTR.exe", "SaintsRowTheThird_DX11.exe", "PlayGTAIV.exe", "PlayGTAV.exe"]
        {
            fs::write(root.join(name), b"game").fixture("write game file");
            fs::write(source.join(name), b"mod").fixture("write fixture");
        }
        fs::write(source.join("loader.asi"), b"loader").fixture("write fixture");

        let install = install_bootstrap(&root, "m", DryRun::Apply).fixture("install");

        const EXPECTED_SKIPPED_GAME_FILES: usize = 4;
        assert_eq!(install.skipped.len(), EXPECTED_SKIPPED_GAME_FILES, "{:?}", install.skipped);
        for name in ["SRTTR.exe", "SaintsRowTheThird_DX11.exe", "PlayGTAIV.exe", "PlayGTAV.exe"]
        {
            assert_eq!(fs::read(root.join(name)).fixture("read"), b"game", "{name} is untouched");
        }
        remove_fixture_tree(&root);
    }

    #[test]
    fn an_uninstall_never_acts_on_another_game_folder()
    {
        // The record stores absolute paths and lives in the game folder's
        // own state, so a copied game folder carries a record naming the
        // original. Uninstalling in the copy restored or removed the
        // original's files and dropped the copy's record.
        let BootstrapFixture { root, source } = fixture("other-folder");
        fs::write(source.join("loader.asi"), b"loader").fixture("write fixture");
        install_bootstrap(&root, "m", DryRun::Apply).fixture("install");
        let copy = root.with_file_name(format!(
            "{}-copy",
            root.file_name().and_then(std::ffi::OsStr::to_str).unwrap_or("game")
        ));
        let state = state_directory(&root);
        for file in crate::prelude::collect_files_recursive(&state).fixture("list state")
        {
            let relative = file.strip_prefix(&root).fixture("relative");
            let destination = copy.join(relative);
            fs::create_dir_all(destination.parent().fixture("parent")).fixture("create copy");
            fs::copy(&file, &destination).fixture("copy state");
        }
        fs::write(copy.join("loader.asi"), b"loader").fixture("copy loader");

        let uninstall = uninstall_bootstrap(&copy, "m", DryRun::Apply);

        assert!(uninstall.is_err(), "the copied record names another folder's files");
        assert_eq!(fs::read(root.join("loader.asi")).fixture("read original"), b"loader", "the original is untouched");
        remove_fixture_tree(&copy);
        remove_fixture_tree(&root);
    }

    #[test]
    fn an_uninstall_refuses_what_its_dry_run_refuses()
    {
        // A real uninstall marked the record in progress before reading it,
        // so it always took the lenient interrupted-install path: a file
        // deleted since the install passed as "unchanged", and the manifest
        // and backups were dropped, while the dry run refused.
        let BootstrapFixture { root, source } = fixture("dry-run-agrees");
        fs::write(source.join("loader.asi"), b"loader").fixture("write fixture");
        install_bootstrap(&root, "m", DryRun::Apply).fixture("install");
        fs::remove_file(root.join("loader.asi")).fixture("delete the installed file");

        let checked = uninstall_bootstrap(&root, "m", DryRun::Check);
        let applied = uninstall_bootstrap(&root, "m", DryRun::Apply);

        assert!(checked.is_err(), "the dry run refuses");
        assert!(applied.is_err(), "the uninstall refuses the same file");
        assert!(
            state_directory(&root).join("bootstrap-installs").join("m.json").is_file(),
            "the install record is kept"
        );
        remove_fixture_tree(&root);
    }

    #[test]
    fn skips_the_game_executable_and_keeps_identical_files()
    {
        let BootstrapFixture { root, source } = fixture("identical");
        fs::write(source.join("gta_sa.exe"), b"bundled exe").fixture("write fixture");
        fs::write(source.join("loader.asi"), b"loader").fixture("write fixture");
        fs::write(root.join("loader.asi"), b"loader").fixture("write fixture");
        let install = install_bootstrap(&root, "m", DryRun::Apply).fixture("install");
        assert_eq!(install.skipped.len(), 1, "the game executable is skipped");
        assert_eq!(install.actions.len(), 1);
        assert_eq!(install.actions[0].action, "unchanged");
        assert_eq!(fs::read(root.join("gta_sa.exe")).fixture("read exe"), b"exe");

        uninstall_bootstrap(&root, "m", DryRun::Apply).fixture("uninstall");
        assert_eq!(
            fs::read(root.join("loader.asi")).fixture("read unchanged"),
            b"loader"
        );
        remove_fixture_tree(&root);
    }

    #[test]
    fn an_interrupted_install_is_recoverable_and_leaves_unapplied_files_alone()
    {
        let BootstrapFixture { root, source } = fixture("interrupted");
        fs::write(source.join("a.asi"), b"new-a").fixture("write fixture");
        fs::write(source.join("d3d9.dll"), b"new-d3d").fixture("write fixture");
        fs::write(root.join("d3d9.dll"), b"original").fixture("write fixture");
        let state = state_directory(&root);
        // Simulate a crash: the overwrite landed and its backup exists, while
        // the new file was never copied.
        fs::write(root.join("d3d9.dll"), b"new-d3d").fixture("write fixture");
        let backup = state.join("bootstrap-backups").join("m").join("1-d3d9.dll");
        fs::create_dir_all(backup.parent().fixture("parent")).fixture("create fixture");
        fs::write(&backup, b"original").fixture("write fixture");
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
                    sha256: Some(sha256_file(&source.join("d3d9.dll")).fixture("hash")),
                },
                BootstrapManifestFile {
                    destination: root.join("a.asi").display().to_string(),
                    action: "copied".to_string(),
                    backup: None,
                    sha256: Some(sha256_file(&source.join("a.asi")).fixture("hash")),
                },
            ],
        };
        write_manifest(
            &state.join("bootstrap-installs").join("m.json"),
            manifest,
        )
        .fixture("write manifest");
        let statuses = collect_bootstrap_installs(&root);
        assert!(statuses[0].in_progress);

        let uninstall = uninstall_bootstrap(&root, "m", DryRun::Apply).fixture("recover");
        assert_eq!(uninstall.actions[0].action, "restored");
        assert_eq!(uninstall.actions[1].action, "unchanged");
        assert_eq!(
            fs::read(root.join("d3d9.dll")).fixture("read restored"),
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
        fs::write(source.join("a.asi"), b"new-a").fixture("write fixture");
        fs::write(root.join("a.asi"), b"tampered").fixture("write fixture");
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
                sha256: Some(sha256_file(&source.join("a.asi")).fixture("hash")),
            }],
        };
        write_manifest(
            &state.join("bootstrap-installs").join("m.json"),
            manifest,
        )
        .fixture("write manifest");
        let error = uninstall_bootstrap(&root, "m", DryRun::Apply).expect_err("tampered file");
        assert!(error.to_string().contains("changed since the install"));
        assert_eq!(fs::read(root.join("a.asi")).fixture("read"), b"tampered");
        assert!(state.join("bootstrap-installs").join("m.json").exists());
        remove_fixture_tree(&root);
    }

    #[test]
    fn an_interrupted_uninstall_is_finished_by_a_rerun()
    {
        let BootstrapFixture { root, source } = fixture("uninstall-resume");
        fs::write(source.join("a.asi"), b"new-a").fixture("write fixture");
        fs::write(source.join("b.asi"), b"new-b").fixture("write fixture");
        fs::write(root.join("a.asi"), b"old-a").fixture("write fixture");
        fs::write(root.join("b.asi"), b"old-b").fixture("write fixture");
        install_bootstrap(&root, "m", DryRun::Apply).fixture("install");

        // A file that changed since the install refuses the uninstall before
        // anything is restored.
        fs::write(root.join("b.asi"), b"tampered").fixture("write fixture");
        uninstall_bootstrap(&root, "m", DryRun::Apply).expect_err("tampered file refuses");
        assert_eq!(fs::read(root.join("a.asi")).fixture("read"), b"new-a", "nothing restored");
        let state = state_directory(&root);
        let manifest_path = state.join("bootstrap-installs").join("m.json");
        let mut manifest: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(&manifest_path).fixture("read manifest"),
        )
        .fixture("parse manifest");
        assert_ne!(manifest["in_progress"], serde_json::json!(true), "the record is not marked");

        // An uninstall interrupted after restoring a.asi: the record is marked
        // in progress and b.asi still holds what the install wrote. A rerun
        // leaves the already-restored file alone and restores the other.
        fs::write(root.join("b.asi"), b"new-b").fixture("write fixture");
        fs::write(root.join("a.asi"), b"old-a").fixture("write fixture");
        manifest["in_progress"] = serde_json::json!(true);
        fs::write(&manifest_path, manifest.to_string()).fixture("write manifest");
        uninstall_bootstrap(&root, "m", DryRun::Apply).fixture("finish uninstall");
        assert_eq!(fs::read(root.join("a.asi")).fixture("read"), b"old-a");
        assert_eq!(fs::read(root.join("b.asi")).fixture("read"), b"old-b");
        assert!(!manifest_path.exists());
        assert!(!state.join("bootstrap-backups").join("m").exists());
        remove_fixture_tree(&root);
    }

    #[test]
    fn status_reports_unchanged_changed_and_missing_files()
    {
        let BootstrapFixture { root, source } = fixture("status");
        fs::write(source.join("loader.asi"), b"loader").fixture("write fixture");
        install_bootstrap(&root, "m", DryRun::Apply).fixture("install");
        let statuses = collect_bootstrap_installs(&root);
        assert_eq!(statuses.len(), 1);
        assert!(!statuses[0].in_progress);
        assert_eq!(statuses[0].changed, 0);
        assert_eq!(statuses[0].missing, 0);

        fs::write(root.join("loader.asi"), b"tampered").fixture("write fixture");
        let statuses = collect_bootstrap_installs(&root);
        assert_eq!(statuses[0].changed, 1);

        fs::remove_file(root.join("loader.asi")).fixture("remove fixture");
        let statuses = collect_bootstrap_installs(&root);
        assert_eq!(statuses[0].missing, 1);
        remove_fixture_tree(&root);
    }

    #[test]
    fn a_failed_install_restores_earlier_files_and_leaves_no_manifest()
    {
        let BootstrapFixture { root, source } = fixture("failure");
        fs::write(source.join("a.asi"), b"new-a").fixture("write fixture");
        fs::write(source.join("b.asi"), b"new-b").fixture("write fixture");
        fs::write(root.join("a.asi"), b"old-a").fixture("write fixture");
        fs::write(root.join("b.asi"), b"old-b").fixture("write fixture");
        let locked = root.join("b.asi");
        let mut permissions = fs::metadata(&locked)
            .fixture("the test fixture is created before this assertion reads it")
            .permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&locked, permissions).fixture("the test fixture is created before this assertion reads it");

        install_bootstrap(&root, "m", DryRun::Apply)
            .expect_err("writing over a read-only destination fails the install");

        assert_eq!(
            fs::read(root.join("a.asi")).fixture("the test fixture is created before this assertion reads it"),
            b"old-a",
            "an earlier overwritten file is restored"
        );
        assert_eq!(
            fs::read(&locked).fixture("the test fixture is created before this assertion reads it"),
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
        for entry in fs::read_dir(&root).fixture("the test fixture is created before this assertion reads it").flatten()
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
        let BootstrapFixture { root, source } = fixture("manager-state");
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

    fn fixture(name: &str) -> BootstrapFixture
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
}
