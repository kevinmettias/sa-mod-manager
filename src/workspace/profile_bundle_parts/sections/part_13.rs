
    /// Export a profile holding one mod `probe` whose config names `package`
    /// and `source_root`, remove both, import the bundle again, and return the
    /// import with the `source_root` it wrote.
    fn round_trip_probe(
        root: &Path,
        package: &Path,
        source_root: &Path,
        imported_as: &str,
    ) -> RoundTripProbe
    {
        let state = state_directory(root);
        let config_path = state.join("mods").join("probe").join("mod.json");
        fs::create_dir_all(config_path.parent().fixture("config dir")).fixture("create fixture");
        fs::write(
            &config_path,
            serde_json::json!({
                "version": 1,
                "id": "probe",
                "package": package,
                "source_root": source_root,
                "enabled": true,
                "install_roots": [{"source": ".", "target": "CLEO", "kind": "cleo"}],
            })
            .to_string(),
        )
        .fixture("write fixture");
        let mut profile = ProfileJson {
            name: "portable".to_string(),
            ..Default::default()
        };
        profile.mods.push(ProfileModEntry {
            id: "probe".to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: config_path.clone(),
            root_overrides: BTreeMap::new(),
        });
        write_profile_json(root, &profile).fixture("write profile");
        let export = export_profile_bundle(root, "portable", None).fixture("export");
        fs::remove_file(state.join("profiles").join("portable.json")).fixture("remove profile");
        fs::remove_file(&config_path).fixture("remove config");

        let import = import_profile_bundle(BundleImportRequest {
        game_root: root,
        bundle_path: Path::new(&export.path),
        name_override: Some(imported_as),
        force: false,
        activate: false,
    })
            .fixture("import");
        let written: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&config_path).fixture("read config")).fixture("parse config");
        let source_root = written
            .get("source_root")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string);
        return RoundTripProbe { import, source_root };
    }
