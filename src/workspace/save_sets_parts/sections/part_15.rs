
    fn write_save(root: &Path, name: &str, body: &[u8])
    {
        fs::create_dir_all(root).fixture("create save root");
        fs::write(root.join(name), body).fixture("write save");
    }
