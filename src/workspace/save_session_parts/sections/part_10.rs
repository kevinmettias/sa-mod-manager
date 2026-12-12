
    /// Fixture paths handed back by `fixture`.
    struct SessionFixture
    {
        root: PathBuf,
        live: PathBuf,
    }

    fn fixture() -> SessionFixture
    {
        // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
        let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-save-session-{}-{}-{}",
            std::process::id(),
            unix_now(),
            unique
        ));
        let live = root.join("live");
        fs::create_dir_all(&live).fixture("create live");
        fs::write(live.join("GTASAsf1.b"), b"pre").fixture("write save");
        return SessionFixture { root, live };
    }
