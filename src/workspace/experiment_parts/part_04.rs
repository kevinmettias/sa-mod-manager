
#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the experiment under judgment is what these name.
    const SECONDS_PER_HOUR: u64 = 3600;
    const SAMPLE_MONEY: i32 = 7_500;
    const SAMPLE_MISSIONS: u32 = 9;

    // scope: allow: the counter only makes generated names unique within this process and carries no other state
    static NEXT_FIXTURE: std::sync::atomic::AtomicU64 =
        std::sync::atomic::AtomicU64::new(0);

    #[test]
    fn records_identity_provenance_and_a_stable_digest()
    {
        let root = fixture();
        let first = collect_experiment_record(&root, "p").fixture("record");
        assert_eq!(first.profile, "p");
        assert_eq!(first.mods.len(), 1);
        assert_eq!(
            first.mods[0].source_tree_sha256.as_deref(),
            Some("sha256:probe")
        );
        assert_eq!(first.environment.mode, "native");
        assert!(first.digest.starts_with("sha256:"));
        let specification = first.specification.as_ref().fixture("specification");
        assert_eq!(specification.profile, "p");
        assert_eq!(specification.environment.mode, "native");
        assert_eq!(specification.mods.len(), 1);
        assert!(specification.digest.starts_with("sha256:"));
        let mut specification_same = specification.clone();
        specification_same.generated_unix += SECONDS_PER_HOUR;
        assert_eq!(
            experiment_specification_digest(&specification_same).fixture("spec digest"),
            specification.digest,
            "the specification digest covers inputs, not when it was written"
        );
        let mut specification_changed = specification.clone();
        specification_changed.mods[0].source_tree_sha256 =
            Some("sha256:different".to_string());
        assert_ne!(
            experiment_specification_digest(&specification_changed).fixture("spec digest"),
            specification.digest
        );
        let design = ExperimentDesign {
            hypothesis: Some("the mod does not change save money".to_string()),
            intervention: Some("complete one mission".to_string()),
            independent_variables: vec!["mod set".to_string()],
            controls: vec!["vanilla profile".to_string()],
            measurements: vec!["save money delta".to_string()],
            validity_criteria: vec!["same starting revision".to_string()],
        };
        write_experiment_design(&root, "p", &design).fixture("design");
        let with_design = collect_experiment_record(&root, "p").fixture("record");
        let designed = with_design
            .specification
            .as_ref()
            .fixture("specification")
            .design
            .as_ref()
            .fixture("design");
        assert_eq!(
            designed.hypothesis.as_deref(),
            Some("the mod does not change save money")
        );
        assert_ne!(
            with_design
                .specification
                .as_ref()
                .fixture("specification")
                .digest,
            specification.digest,
            "the design is part of the experiment specification identity"
        );
        let results = ExperimentResults {
            observations: vec!["money unchanged".to_string()],
            outcome: Some(ExperimentOutcome::Confirmed),
            conclusion: Some("the mod did not alter money".to_string()),
            evidence: vec!["save money delta was zero".to_string()],
            recorded_unix: 0,
        };
        write_experiment_results(&root, "p", &results).fixture("results");
        let with_results = collect_experiment_record(&root, "p").fixture("record");
        assert_eq!(
            with_results
                .results
                .as_ref()
                .and_then(|results| results.outcome),
            Some(ExperimentOutcome::Confirmed)
        );
        assert_eq!(
            with_results.digest, with_design.digest,
            "results are evidence, not environment identity"
        );
        let spec_export =
            export_experiment_specification(&root, "p", Some(&root.join("spec.json")))
                .fixture("export specification");
        assert!(Path::new(&spec_export.path).is_file());
        let stored_spec: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(&spec_export.path).fixture("read spec"),
        )
        .fixture("valid spec json");
        assert_eq!(
            stored_spec
                .get("digest")
                .and_then(serde_json::Value::as_str),
            Some(
                with_design
                    .specification
                    .as_ref()
                    .fixture("specification")
                    .digest
                    .as_str()
            )
        );
        let mut same = first.clone();
        same.generated_unix += SECONDS_PER_HOUR;
        same.game_root = "D:\\other-install".to_string();
        same.manager_version = "9.9.9".to_string();
        assert_eq!(
            experiment_digest(&same).fixture("digest"),
            first.digest,
            "timestamps, paths and the manager version do not change identity"
        );
        let mut changed = first.clone();
        changed.mods[0].source_tree_sha256 = Some("sha256:different".to_string());
        assert_ne!(
            experiment_digest(&changed).fixture("digest"),
            first.digest,
            "a different mod source changes the digest"
        );
        let export = export_experiment(&root, "p", None).fixture("export");
        assert!(Path::new(&export.path).is_file());
        let stored: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(&export.path).fixture("read export"),
        )
        .fixture("valid json");
        assert_eq!(
            stored.get("digest").and_then(serde_json::Value::as_str),
            Some(first.digest.as_str())
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn compares_two_saved_records_without_the_current_environment()
    {
        let root = fixture();
        let first = export_experiment(&root, "p", Some(&root.join("a.json")))
            .fixture("first export");
        let same = compare_experiment_files(
            Path::new(&first.path),
            Path::new(&first.path),
        )
        .fixture("compare");
        assert!(same.matches);
        assert!(same.notes.is_empty());

        fs::write(
            state_directory(&root)
                .join("library")
                .join("probe")
                .join("import.json"),
            r#"{"version":1,"id":"probe","package":"x","file_count":2,"total_bytes":9,"source_tree_sha256":"sha256:changed"}"#,
        )
        .fixture("change identity");
        let second = export_experiment(&root, "p", Some(&root.join("b.json")))
            .fixture("second export");
        let changed = compare_experiment_files(
            Path::new(&first.path),
            Path::new(&second.path),
        )
        .fixture("compare");
        assert!(!changed.matches);
        assert!(
            changed
                .notes
                .iter()
                .any(|note| note.contains("probe") && note.contains("hash differs")),
            "{:?}",
            changed.notes
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn record_includes_external_artifacts_linked_to_the_active_revision()
    {
        let root = fixture();
        let live = root.join("live-saves");
        fs::create_dir_all(&live).fixture("live saves");
            let sample_save_bytes_value =
            super::super::save_inspect::sample_save_bytes(SAMPLE_MONEY, SAMPLE_MISSIONS);
        fs::write(
            live.join("GTASAsf2.b"),sample_save_bytes_value,
        )
        .fixture("save file");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots))
            .fixture("create set");
        let revision = read_save_set_index(&root, "main")
            .fixture("index")
            .revisions[0]
            .id
            .clone();
        let recording = root.join("input-recording.json");
        fs::write(&recording, br#"{"events":[]}"#).fixture("recording");
        link_save_artifact(
            &SaveRevisionTarget {
                game_root: &root,
                set: "main",
                revision_id: &revision,
            },
            &SaveArtifactLink {
                provider: "input-lab",
                format: Some("events"),
                path: &recording,
            },
        )
        .fixture("link");
        let mut profile = load_profile_for_edit(&root, "p").fixture("profile");
        profile
            .extra
            .insert("save_set".to_string(), serde_json::json!("main"));
        write_profile_json(&root, &profile).fixture("bind");

        let export = export_experiment(&root, "p", Some(&root.join("record.json")))
            .fixture("export");
        let set = export.record.save_set.fixture("save set");
        assert_eq!(set.linked_artifacts.len(), 1);
        assert_eq!(set.linked_artifacts[0].provider, "input-lab");
        assert!(set.linked_artifacts[0].sha256.starts_with("sha256:"));
        assert!(
            set.content_sha256
                .as_deref()
                .is_some_and(|hash| hash.starts_with("sha256:")),
            "the active revision has a content identity independent of its id"
        );
        let bundle =
            export_experiment_bundle(&root, "p", Some(&root.join("bundle")))
                .fixture("bundle");
        assert!(bundle.matches, "{:?}", bundle.notes);
        assert!(Path::new(&bundle.specification).is_file());
        assert!(Path::new(&bundle.record).is_file());
        assert!(Path::new(&bundle.manifest).is_file());
        assert!(bundle.manifest_digest.starts_with("sha256:"));
        let save = set.save.fixture("semantic save metadata");
        assert_eq!(save.money, Some(i64::from(SAMPLE_MONEY)));
        assert_eq!(save.missions, Some(SAMPLE_MISSIONS));

        // An artifact edited after linking no longer matches its recorded hash;
        // verify must catch it even though the record's digest is unchanged.
        fs::write(&recording, br#"{"events":[1]}"#).fixture("edit recording");
        let verified = verify_experiment(&root, Path::new(&export.path))
            .fixture("verify");
        assert!(!verified.matches);
        assert!(
            verified
                .notes
                .iter()
                .any(|note| note.contains("artifact changed")),
            "{:?}",
            verified.notes
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn verify_compares_a_record_with_the_current_environment()
    {
        let root = fixture();
        let export = export_experiment(&root, "p", None).fixture("export");
        let same = verify_experiment(&root, Path::new(&export.path)).fixture("verify");
        assert!(same.matches);
        assert!(same.notes.is_empty());

        fs::write(
            state_directory(&root)
                .join("library")
                .join("probe")
                .join("import.json"),
            r#"{"version":1,"id":"probe","package":"x","file_count":2,"total_bytes":9,"source_tree_sha256":"sha256:changed"}"#,
        )
        .fixture("change identity");
        let changed = verify_experiment(&root, Path::new(&export.path)).fixture("verify");
        assert!(!changed.matches);
        assert!(
            changed
                .notes
                .iter()
                .any(|note| note.contains("probe") && note.contains("hash differs")),
            "{:?}",
            changed.notes
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn fixture() -> PathBuf
    {
        let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-experiment-{}-{}-{}",
            std::process::id(),
            unix_now(),
            unique
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("library").join("probe").join("source"))
            .fixture("library source");
        fs::write(
            state.join("library").join("probe").join("import.json"),
            r#"{"version":1,"id":"probe","package":"x","file_count":1,"total_bytes":1,"source_tree_sha256":"sha256:probe"}"#,
        )
        .fixture("import identity");
        let config = state.join("mods").join("probe").join("mod.json");
        fs::create_dir_all(config.parent().fixture("config parent")).fixture("config dir");
        fs::write(
            &config,
            r#"{"version":1,"id":"probe","package":"x","enabled":true,"install_roots":[]}"#,
        )
        .fixture("config");
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile.mods.push(ProfileModEntry {
            id: "probe".to_string(),
            enabled: true,
            load_order: 0,
            config,
            root_overrides: BTreeMap::new(),
        });
        write_profile_json(&root, &profile).fixture("profile");
        return root;
    }
}
