
    #[test]
    fn a_mandatory_forge_dependency_with_an_ordering_is_still_required()
    {
        // Forge folds `ordering = AFTER|BEFORE` into the dependency's kind, so
        // a mandatory dependency that also orders itself was read as ordering
        // only: a missing one was never reported and `deps --satisfy` never
        // enabled the mod providing it.
        let root = fixture_root();
        let config = |id: &str, format: &str, dependencies: serde_json::Value| {
            write_json(
                &state_directory(&root).join("mods").join(id).join("mod.json"),
                &serde_json::json!({
                    "version": 1,
                    "id": id,
                    "package": root.join("packages").join(id).display().to_string(),
                    "enabled": true,
                    "install_roots": [],
                    "package_metadata": [{
                        "source": "metadata",
                        "format": format,
                        "id": id,
                        "name": id,
                        "version": "1.0.0",
                        "dependencies": dependencies
                    }]
                }),
            );
        };
        config(
            "app",
            "forge",
            serde_json::json!([declared_entry("after", "absentmod"), declared_entry("before", "library")]),
        );
        config("library", "forge", serde_json::json!([]));
        // A plugin's masters order it too, but the game's own masters are no
        // mod the manager could provide: they stay ordering only.
        config("plugin", "bethesda", serde_json::json!([declared_entry("after", "Skyrim.esm")]));
        write_profile_row(&root, "app", ProfileRowState::Enabled);
        write_profile_row(&root, "library", ProfileRowState::Disabled);
        write_profile_row(&root, "plugin", ProfileRowState::Enabled);

        let requirements = collect_declared_requirements(&root, "test").fixture("collect");

        assert_eq!(status_of(&requirements, "absentmod"), DECLARED_STATUS_MISSING);
        assert_eq!(status_of(&requirements, "library"), DECLARED_STATUS_AVAILABLE);
        assert!(
            !requirements
                .iter()
                .any(|requirement| requirement.dependency == "Skyrim.esm"),
            "{requirements:?}"
        );
        let report = satisfy_declared_dependencies(&root, "test").fixture("satisfy");
        assert_eq!(report.enabled.len(), 1);
        assert_eq!(report.enabled[0].provider, "library");
        crate::test_support::remove_fixture_tree(&root);
    }
