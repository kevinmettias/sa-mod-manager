
    fn write_mod(root: &Path, id: &str, metadata_id: &str, links: ModLinks<'_>)
    {
        let fixture = DeclaredFixture {
            metadata_id,
            format: "fabric",
            depends: links.depends,
            versioned_depends: &[],
            breaks: links.breaks,
        };
        write_mod_fixture(root, id, &fixture);
    }
