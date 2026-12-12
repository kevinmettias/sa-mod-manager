
    /// Fixture paths handed back by `fixture`.
    struct UpdateFixture
    {
        root: PathBuf,
        v1: PathBuf,
        v2: PathBuf,
    }

    fn fixture() -> UpdateFixture
    {
        // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
        let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-update-apply-{}-{}-{}",
            std::process::id(),
            unix_now(),
            unique
        ));
        let game = root.join("game");
        fs::create_dir_all(&game).fixture("create game");
        fs::write(game.join("gta_sa.exe"), b"exe").fixture("write exe");
        let v1 = root.join("v1.zip");
        let v2 = root.join("v2.zip");
        write_zip(&v1, "Mod.asi", b"one");
        write_zip(&v2, "Mod.asi", b"two");
        return UpdateFixture { root, v1, v2 };
    }
