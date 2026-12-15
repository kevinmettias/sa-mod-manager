//! Tests of the conflict item: protected targets counted apart, undecided external-tool targets and copy/step collisions named.

use super::*;

#[test]
fn a_protected_target_is_counted_apart_from_a_copiable_conflict()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-gate-protected-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
    let mut configs = Vec::new();
    for (id, exe, shared) in
    [
        ("a", "exe-a", "one"),
        ("b", "exe-b", "two"),
    ]
    {
        let source = root.join("sources").join(id);
        fs::create_dir_all(source.join("payload")).fixture("create source");
        fs::write(source.join("payload").join("gta_sa.exe"), exe).fixture("write payload");
        fs::write(source.join("payload").join("settings.ini"), shared).fixture("write payload");
        let config_path = state_directory(&root)
            .join("mods")
            .join(id)
            .join("mod.json");
        fs::create_dir_all(config_path.parent().fixture("mod dir")).fixture("create mod dir");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"{id}","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"payload","target":".","kind":"direct","enabled":true,"optional":false}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write config");
        configs.push(config_path);
    }
    let mut profile = ProfileJson {
        name: "p".to_string(),
        ..Default::default()
    };
    for (index, (id, config)) in ["a", "b"]
        .into_iter()
        .zip(&configs)
        .enumerate()
    {
        profile.mods.push(ProfileModEntry {
            id: id.to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER + index as i32,
            config: config.clone(),
            root_overrides: BTreeMap::new(),
        });
    }
    write_profile_json(&root, &profile).fixture("write profile");

    let report = collect_completion_gate(&root, "p").fixture("gate");
    let item = report
        .items
        .iter()
        .find(|item| item.id == "conflicts")
        .fixture("conflicts item");
    assert_eq!(item.status, GateStatus::Attention);
    assert!(
        item.detail.contains("1 conflicting target(s), 1 protected"),
        "{}",
        item.detail
    );
    assert!(
        item.evidence.iter().all(|line| line != "gta_sa.exe"),
        "protected targets are not evidence of an unresolved conflict: {:?}",
        item.evidence
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn undecided_external_steps_are_named_with_a_suggestion()
{
    let suggestion = crate::workspace::compat::StepSuggestion {
        target: "vehicles.rpf::common/data/vehicles.ide".to_string(),
        providers: vec!["a".to_string(), "b".to_string()],
        suggested: "b".to_string(),
    };
    let evidence = step_suggestion_evidence(&[suggestion], EVIDENCE_LIMIT);
    assert_eq!(evidence.len(), 1);
    let [line] = evidence.as_slice() else
    {
        panic!("expected one external-step line, got {evidence:?}");
    };
    assert!(
        line.contains("vehicles.rpf::common/data/vehicles.ide"),
        "the target is named: {evidence:?}"
    );
    assert!(
        line.contains("providers: a, b") && line.contains("suggested: b"),
        "the providers and the load-order suggestion are named: {evidence:?}"
    );
    assert_eq!(
        step_suggestion_evidence(&[], EVIDENCE_LIMIT),
        Vec::<String>::new(),
        "a decided profile adds no external-step lines"
    );
}

#[test]
fn cross_kind_collisions_name_the_copier_and_the_step_writer()
{
    let collision = crate::workspace::compat::CrossKindCollision {
        target: "enbseries.ini".to_string(),
        copies: vec!["presets".to_string()],
        steps: vec!["quantv".to_string()],
        chosen: None,
    };
    let evidence = cross_kind_evidence(&[collision], EVIDENCE_LIMIT);
    assert_eq!(evidence.len(), 1);
    let [line] = evidence.as_slice() else
    {
        panic!("expected one collision line, got {evidence:?}");
    };
    assert!(line.contains("enbseries.ini"), "{evidence:?}");
    assert!(line.contains("copied: presets"), "{evidence:?}");
    assert!(line.contains("step: quantv"), "{evidence:?}");
}
