
    fn write_mod_fixture(root: &Path, id: &str, fixture: &DeclaredFixture<'_>)
    {
        let mut dependencies: Vec<serde_json::Value> = Vec::new();
        dependencies.extend(
            fixture
                .depends
                .iter()
                .map(|dependency| declared_entry("requires", dependency)),
        );
        dependencies.extend(
            fixture
                .versioned_depends
                .iter()
                .map(|(dependency, version)| {
                    serde_json::json!({
                        "id": dependency,
                        "kind": "requires",
                        "mandatory": true,
                        "version": version,
                    })
                }),
        );
        dependencies.extend(
            fixture
                .breaks
                .iter()
                .map(|dependency| declared_entry("conflicts", dependency)),
        );
        write_json(
            &state_directory(root).join("mods").join(id).join("mod.json"),
            &serde_json::json!({
                "version": 1,
                "id": id,
                "package": root.join("packages").join(id).display().to_string(),
                "enabled": true,
                "install_roots": [],
                "package_metadata": [{
                    "source": "metadata",
                    "format": fixture.format,
                    "id": fixture.metadata_id,
                    "name": fixture.metadata_id,
                    "version": "1.0.0",
                    "dependencies": dependencies
                }]
            }),
        );
    }
