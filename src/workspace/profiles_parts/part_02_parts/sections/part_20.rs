
    fn remove_test_profile(path: &Path)
    {
        if path.exists()
        {
            fs::remove_dir_all(path).fixture("the test fixture is created before this assertion reads it");
        }
    }
