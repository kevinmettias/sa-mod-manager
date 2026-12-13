    #[test]
    fn an_install_rolls_back_in_a_copy_of_the_game_folder()
    {
        // A journal names every file by its absolute path. A game folder moved
        // (Steam's "Move install folder") or copied takes its installed mods
        // and their journals along; every record then named the old place, and
        // rollback refused each one as escaping the game root, so no installed
        // mod could be uninstalled. A copy must restore its own files and leave
        // the original's alone. (A move is the case below: this process keeps
        // its log open inside the first game folder, which Windows will not
        // rename.)
        let fixture = moved_game_fixture("rollback_copied_install");
        let before = fixture.join("Before");
        fs::create_dir_all(&before).fixture("create game");
        fs::write(before.join("gta_sa.exe"), b"exe").fixture("write exe");
        let package = fixture.join("Pack");
        write_file(&package.join("modloader").join("pack").join("a.dff"), "modded");
        write_file(&package.join("modloader").join("pack").join("b.dff"), "added");
        let options = CommandOptions {
            game_root: before.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let report = crate::planning::analyze_package(&package, &before).fixture("analyze");
        let plan = crate::planning::build_install_plan(&report, &options);
        let target = plan.operations.first().fixture("one install root").target_root.clone();
        let pack_folder = target.strip_prefix(&before).fixture("target in the game").to_path_buf();
        write_file(&target.join("a.dff"), "original");
        crate::planning::apply_install_plan_with_overrides(&package, &plan, &[]).fixture("install");
        let after = fixture.join("After");
        copy_tree_contents(&before, &after).fixture("copy the game folder");
        let journal = only_journal(&after);

        rollback_journal(&journal, &after).fixture("roll the install back in the copy");

        let pack = after.join(&pack_folder);
        assert_eq!(fs::read_to_string(pack.join("a.dff")).fixture("read restored"), "original");
        assert!(!pack.join("b.dff").exists(), "the installed file is removed");
        let original = before.join(&pack_folder);
        assert_eq!(fs::read_to_string(original.join("a.dff")).fixture("read original"), "modded");
        assert!(original.join("b.dff").exists(), "the original game folder is left alone");
        remove_directory_if_exists(&fixture).fixture("remove fixture");
    }

    fn only_journal(game_root: &Path) -> PathBuf
    {
        let journals: Vec<PathBuf> = fs::read_dir(state_directory(game_root).join("journals"))
            .fixture("list journals")
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.extension().is_some_and(|extension| extension == "journal"))
            .collect();
        assert_eq!(journals.len(), 1, "{journals:?}");
        return journals[0].clone();
    }

    #[test]
    fn an_older_journal_rolls_back_after_the_game_folder_moved()
    {
        // A journal written before the game root was recorded still names its
        // backups inside the old game folder's state folder, which says where
        // the game was.
        let fixture = moved_game_fixture("rollback_moved_legacy");
        let before = fixture.join("Before");
        let dest = before.join("data").join("handling.cfg");
        let backup = state_directory(&before).join("backups").join("tx").join("data").join("handling.cfg");
        let added = before.join("modloader").join("added.dff");
        let journal = state_directory(&before).join("journals").join("tx.journal");
        write_file(&dest, "modded");
        write_file(&backup, "vanilla");
        write_file(&added, "added");
        write_journal(
            &journal,
            &[
                backup_line(&dest, &backup),
                copy_line(&fixture.join("source").join("handling.cfg"), &dest),
                new_line(&added),
                copy_line(&fixture.join("source").join("added.dff"), &added),
            ],
        );
        let after = fixture.join("After");
        fs::rename(&before, &after).fixture("move the game folder");

        rollback_journal(&state_directory(&after).join("journals").join("tx.journal"), &after)
            .fixture("roll back after the move");

        assert_eq!(
            fs::read_to_string(after.join("data").join("handling.cfg")).fixture("read restored"),
            "vanilla"
        );
        assert!(!after.join("modloader").join("added.dff").exists(), "the added file is removed");
        assert!(!before.exists(), "nothing is written to the old place");
        remove_directory_if_exists(&fixture).fixture("remove fixture");
    }

    #[test]
    fn rollback_restores_and_removes_files_marked_read_only_since()
    {
        // A player or a tool marks a config read-only to keep its settings.
        // Windows refuses to replace or delete a read-only file, so cleanup
        // could not put the original back over it, or take a mod's new file
        // out, and the run stayed applied.
        let game_root = test_root("rollback_read_only");
        let dest = game_root.join("data").join("settings.ini");
        let backup = state_directory(&game_root).join("backups").join("tx").join("data").join("settings.ini");
        let added = game_root.join("modloader").join("added.ini");
        let journal = state_directory(&game_root).join("journals").join("tx.journal");
        write_file(&dest, "modded");
        write_file(&backup, "vanilla");
        write_file(&added, "added");
        write_journal(
            &journal,
            &[
                backup_line(&dest, &backup),
                copy_line(&game_root.join("source").join("settings.ini"), &dest),
                new_line(&added),
                copy_line(&game_root.join("source").join("added.ini"), &added),
            ],
        );
        for path in read_only_paths(&dest, &added)
        {
            let mut permissions = fs::metadata(path).fixture("metadata").permissions();
            permissions.set_readonly(true);
            fs::set_permissions(path, permissions).fixture("mark read-only");
        }

        rollback_journal(&journal, &game_root).fixture("roll back over read-only files");

        assert_eq!(fs::read_to_string(&dest).fixture("read restored"), "vanilla");
        assert!(!added.exists(), "the added file is removed");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

/// How many restored paths the fixture marks read-only.
const READ_ONLY_PATH_COUNT: usize = 2;

/// The two restored paths the fixture marks read-only before rolling back.
fn read_only_paths<'a>(dest: &'a Path, added: &'a Path) -> [&'a Path; READ_ONLY_PATH_COUNT]
{
    return [dest, added];
}

    fn moved_game_fixture(name: &str) -> PathBuf
    {
        let fixture = env::temp_dir().join(format!("sa-mod-manager-{name}-{}-{}", std::process::id(), unix_now()));
        remove_directory_if_exists(&fixture).fixture("clear fixture");
        fs::create_dir_all(&fixture).fixture("create fixture");
        return fixture;
    }
