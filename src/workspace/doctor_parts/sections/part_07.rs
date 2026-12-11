
    /// Windows temp cleanup can lose a race with a scanner or indexer that
    /// still holds a newly written fixture. Retry briefly rather than turning a
    /// passing check into a failed test at teardown.
    fn remove_fixture(root: &Path)
    {
        for _ in 0..WAIT_ATTEMPTS
        {
            match fs::remove_dir_all(root)
            {
                Ok(()) => return,
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => return,
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(WAIT_POLL_MS)),
            }
        }
        fs::remove_dir_all(root).fixture("remove fixture");
    }
