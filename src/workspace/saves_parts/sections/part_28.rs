    /// Fixture paths handed back by `snapshot_fixture`.
    struct SnapshotFixture
    {
        root: PathBuf,
        saves: PathBuf,
        policy: ResolvedSavePolicy,
    }

    fn snapshot_fixture(name: &str, retention: usize) -> SnapshotFixture
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-prune-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let saves = root.join("saves");
        fs::create_dir_all(&saves).fixture("create fixture");
        fs::write(saves.join("GTASAsf1.b"), b"one").fixture("write save");
        let policy = ResolvedSavePolicy {
            adapter: None,
            mode: SaveBackupMode::Snapshot,
            save_root: Some(saves.clone()),
            backup_dir: root.join("backups"),
            retention,
        };
        return SnapshotFixture { root, saves, policy };
    }
