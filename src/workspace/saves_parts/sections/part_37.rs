    /// The two save folders the fixture shares between games.
    const SAMPLE_SAVE_FOLDERS: [&str; 2] = ["other-game-saves", "saves"];

    #[test]
    fn a_snapshot_of_another_save_folder_is_neither_reused_nor_pruned()
    {
        // A backup folder set in the settings is shared by every game, and
        // every game has a `default` profile. Snapshots were matched by
        // profile name alone: a launch reused another game's snapshot as its
        // own backup, and retention removed another game's save backups.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-shared-backups-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let backups = root.join("backups");
        let policy_for = |saves: &Path| {
            return ResolvedSavePolicy {
                adapter: None,
                mode: SaveBackupMode::Snapshot,
                save_root: Some(saves.to_path_buf()),
                backup_dir: backups.clone(),
                retention: 1,
            };
        };
        let other_saves = root.join("other-game-saves");
        let saves = root.join("saves");
        for name in SAMPLE_SAVE_FOLDERS
        {
            let folder = root.join(name);
            fs::create_dir_all(&folder).fixture("create fixture");
            fs::write(folder.join("GTASAsf1.b"), b"slot one").fixture("write save");
        }
        let other = snapshot_saves(&root.join("other-game"), "default", &policy_for(&other_saves), "launch")
            .fixture("snapshot")
            .fixture("the other game's snapshot");

        let first = snapshot_saves(&root.join("game"), "default", &policy_for(&saves), "launch")
            .fixture("snapshot")
            .fixture("this game's snapshot");
        fs::write(saves.join("GTASAsf1.b"), b"slot one, later").fixture("write save");
        snapshot_saves(&root.join("game"), "default", &policy_for(&saves), "launch").fixture("snapshot");

        assert_ne!(first.id, other.id, "another game's snapshot is not this game's backup");
        assert!(
            Path::new(&other.directory).join("GTASAsf1.b").is_file(),
            "this game's retention leaves another game's backup alone"
        );
        assert!(!Path::new(&first.directory).exists(), "this game's own retention still applies");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
