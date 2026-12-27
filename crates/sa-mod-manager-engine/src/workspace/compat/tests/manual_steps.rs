//! Tests for external-tool step and bootstrap collisions, declared step targets, suggestions and recorded choices.

use super::*;

#[test]
fn two_openiv_packages_with_one_file_name_do_not_collide()
{
    // Unrelated mods often name their OpenIV package `Install.oiv`. The
    // name says nothing about where it writes (its assembly does, and
    // those targets are compared on their own), so two of them were a
    // false "apply one" warning.
    let installer = |path: &str| ManualPayload {
        path: path.to_string(),
        tool: "OpenIV".to_string(),
        reason: String::new(),
        readme_evidence: None,
        choice_group: None,
    };
    let first = vec![installer("Install.oiv")];
    let second = vec![installer("install.OIV")];
    let mods = vec![("a".to_string(), first.as_slice()), ("b".to_string(), second.as_slice())];

    let root = crate::test_support::test_fixture_root("installer-package-names");
    fs::create_dir_all(&root).fixture("create the game folder");
    fs::write(root.join("GTA5.exe"), b"exe").fixture("write the executable");
    let installs_oiv = crate::game::GameContext::resolve(&root);
    assert!(manual_step_collisions_from(&mods, &installs_oiv).is_empty());
    // To a game without that installer the two steps name one file.
    assert_eq!(manual_step_collisions_from(&mods, &no_game()).len(), 1);
    crate::test_support::remove_fixture_tree(&root);
}

/// A folder no loaded package claims.
fn no_game() -> crate::game::GameContext
{
    return crate::game::GameContext::resolve(Path::new("sa-mod-manager-no-game"));
}

#[test]
fn shared_external_tool_paths_are_reported_as_collisions()
{
    let payload = |path: &str| ManualPayload {
        path: path.to_string(),
        tool: "OpenIV".to_string(),
        reason: String::new(),
        readme_evidence: None,
        choice_group: None,
    };
    let first = vec![
        payload("update/GTAIV.EFLC.FusionFix/IV/GTAIV.FusionFix.img"),
        payload("unique.img"),
    ];
    let second = vec![payload(
        "UPDATE/gtaiv.eflc.fusionfix/iv/GTAIV.FusionFix.img",
    )];
    let uninstall = vec![ManualPayload {
        path: "update/GTAIV.EFLC.FusionFix/IV/GTAIV.FusionFix.img".to_string(),
        tool: "uninstall".to_string(),
        reason: String::new(),
        readme_evidence: None,
        choice_group: None,
    }];
    let mods = vec![
        ("a".to_string(), first.as_slice()),
        ("b".to_string(), second.as_slice()),
        ("c".to_string(), uninstall.as_slice()),
    ];
    let collisions = manual_step_collisions_from(&mods, &no_game());
    assert_eq!(collisions.len(), 1, "only the shared install path collides");
    assert_eq!(
        collisions.first().fixture("one collision").providers,
        vec!["a".to_string(), "b".to_string()],
        "uninstallers are removal steps, not shared targets"
    );
}

#[test]
fn a_copied_file_and_an_external_step_on_the_same_target_collide()
{
    let copies = vec![
        (
            "pc/data/timecyclemodifiers2.dat".to_string(),
            vec![
                "simple_enb".to_string(),
                "responsive_plus_gta_iv".to_string(),
            ],
        ),
        ("plugins/only.asi".to_string(), vec!["only".to_string()]),
    ];
    // Real GTA IV evidence: the case differs and the path is a game file.
    let steps = vec![
        ManualStepTarget {
            target: "PC/Data/TimecycleModifiers2.dat".to_string(),
            providers: vec!["rivers_of_blood".to_string()],
            chosen: None,
        },
        ManualStepTarget {
            target: "update/update.rpf::common/data/ai/weapons.meta".to_string(),
            providers: vec!["only".to_string()],
            chosen: None,
        },
    ];
    let collisions = cross_kind_collisions_from(&copies, &steps);
    assert_eq!(
        collisions.len(),
        1,
        "only a game file both claimed by a copy and a step collides"
    );
    let collision = collisions.first().fixture("one collision");
    assert_eq!(collision.target, "PC/Data/TimecycleModifiers2.dat");
    assert_eq!(
        collision.copies,
        vec!["simple_enb".to_string(), "responsive_plus_gta_iv".to_string()]
    );
    assert_eq!(collision.steps, vec!["rivers_of_blood".to_string()]);
}

#[test]
fn duplicate_bootstrap_files_are_reported_once_per_provider()
{
    let per_mod = vec![
        (
            "sa_essentials_pack".to_string(),
            vec![
                "vorbisFile.dll".to_string(),
                "vorbisHooked.dll".to_string(),
            ],
        ),
        (
            "silents_asi_loader_13".to_string(),
            vec![
                "VORBISFILE.DLL".to_string(),
                "vorbisHooked.dll".to_string(),
            ],
        ),
        ("solo".to_string(), vec!["d3d9.dll".to_string()]),
    ];
    let mut collisions = bootstrap_collisions_from(&per_mod);
    assert_eq!(collisions.len(), SAMPLE_FILE_COUNT, "a single-provider file is not a collision");
    let vorbis_file = collisions.first().fixture("the vorbisFile.dll collision");
    assert_eq!(vorbis_file.target, "vorbisFile.dll");
    assert_eq!(
        vorbis_file.providers,
        vec![
            "sa_essentials_pack".to_string(),
            "silents_asi_loader_13".to_string()
        ],
        "providers stay in load order and are not repeated"
    );
    assert_eq!(collisions.get(1).fixture("the vorbisHooked.dll collision").target, "vorbisHooked.dll");

    let mut choices = BTreeMap::new();
    choices.insert(
        "vorbisfile.dll".to_string(),
        "SILENTS_ASI_LOADER_13".to_string(),
    );
    apply_bootstrap_choices(&mut collisions, &choices);
    assert_eq!(
        collisions.first().fixture("the vorbisFile.dll collision").chosen.as_deref(),
        Some("silents_asi_loader_13"),
        "the recorded provider is canonicalized"
    );
    assert_eq!(
        collisions.get(1).fixture("the vorbisHooked.dll collision").chosen,
        None,
        "an unchecked file stays undecided"
    );
}

#[test]
fn recorded_choices_apply_to_copy_and_step_collisions()
{
    let mut collisions = vec![CrossKindCollision {
        target: "pc/data/timecyclemodifiers2.dat".to_string(),
        copies: vec!["earlier".to_string()],
        steps: vec!["stepper".to_string()],
        chosen: None,
    }];
    assert_eq!(
        collisions.first().fixture("one collision").providers(),
        vec!["earlier".to_string(), "stepper".to_string()],
        "a choice may name either half"
    );
    let mut choices = BTreeMap::new();
    choices.insert(
        "PC/Data/TimecycleModifiers2.dat".to_ascii_lowercase(),
        "Stepper".to_string(),
    );
    apply_cross_kind_choices(&mut collisions, &choices);
    assert_eq!(
        collisions.first().fixture("one collision").chosen.as_deref(),
        Some("stepper"),
        "the stored decision uses the provider's canonical spelling"
    );
    choices.insert(
        "pc/data/timecyclemodifiers2.dat".to_string(),
        "gone".to_string(),
    );
    apply_cross_kind_choices(&mut collisions, &choices);
    assert_eq!(
        collisions.first().fixture("one collision").chosen,
        None,
        "a stale provider name is not applied"
    );
}

fn payload_shape(path: &str, tool: &str) -> ManualPayload
{
    return ManualPayload {
        path: path.to_string(),
        tool: tool.to_string(),
        reason: String::new(),
        readme_evidence: None,
        choice_group: None,
    };
}

#[test]
fn shared_external_tool_paths_collide_after_normalization()
{
    let first = vec![payload_shape("Update\\Update.rpf/common/data/x.ymt", "OpenIV")];
    let second = vec![payload_shape("update/update.rpf/common/data/x.ymt", "OpenIV")];
    let mods = vec![
        ("beta".to_string(), second.as_slice()),
        ("alpha".to_string(), first.as_slice()),
    ];
    let collisions = manual_step_collisions_from(&mods, &no_game());
    assert_eq!(collisions.len(), 1);
    let collision = collisions.first().fixture("one collision");
    assert_eq!(
        collision.path.to_ascii_lowercase(),
        "update/update.rpf/common/data/x.ymt"
    );
    assert_eq!(
        collision.providers,
        vec!["alpha".to_string(), "beta".to_string()]
    );
}

#[test]
fn uninstall_and_save_steps_never_collide()
{
    let first = vec![
        payload_shape("Uninstaller.oiv", "uninstall"),
        payload_shape("save.ini", "game saves"),
        payload_shape("same.dll", "manual placement"),
    ];
    let second = vec![
        payload_shape("Uninstaller.oiv", "uninstall"),
        payload_shape("save.ini", "game saves"),
    ];
    let mods = vec![
        ("alpha".to_string(), first.as_slice()),
        ("beta".to_string(), second.as_slice()),
    ];
    assert!(
        manual_step_collisions_from(&mods, &no_game()).is_empty(),
        "removal and save steps are alternatives, not shared targets"
    );
}

#[test]
fn shared_install_targets_are_reported_once_per_mod()
{
    let per_mod = vec![
        (
            "alpha".to_string(),
            vec![
                "update/update.rpf::common/data/ai/weapons.meta".to_string(),
                "Update/Update.rpf::common/data/ai/weapons.meta".to_string(),
            ],
        ),
        (
            "beta".to_string(),
            vec![
                "update/update.rpf::common/data/ai/weapons.meta".to_string(),
                "common.rpf::data/pedhealth.meta".to_string(),
            ],
        ),
    ];
    let shared = manual_step_targets_from(&per_mod, SingleProviderFilter::SharedOnly);
    assert_eq!(shared.len(), 1);
    let everything = manual_step_targets_from(&per_mod, SingleProviderFilter::Include);
    assert_eq!(everything.len(), SAMPLE_FILE_COUNT);
    assert_eq!(shared.len(), 1);
    let target = shared.first().fixture("one shared target");
    assert_eq!(
        target.providers,
        vec!["alpha".to_string(), "beta".to_string()]
    );
    assert!(target
        .target
        .to_ascii_lowercase()
        .starts_with("update/update.rpf::"));
}


#[test]
fn step_suggestions_pick_the_load_order_latest_provider()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-step-suggest-{}-{}",
        std::process::id(),
        unix_now()
    ));
    ensure_state(&root).fixture("create fixture");
    fs::write(root.join("GTA5.exe"), b"exe").fixture("write the executable");
    let mut configs = Vec::new();
    for (id, model) in step_suggestions_pick_the_load_order_latest_provider_cases()
    {
        let source = root.join("sources").join(id);
        let package = source.join("pkg.oiv");
        fs::create_dir_all(&package).fixture("create fixture");
        let assembly = format!(
            "<package><content><archive path=\"update/update.rpf\"><add source=\"{model}\">common/data/shared.meta</add></archive></content></package>"
        );
        fs::write(package.join("assembly.xml"), assembly).fixture("write fixture");
        let config = state_directory(&root)
            .join("mods")
            .join(id)
            .join("mod.json");
        fs::create_dir_all(config.parent().fixture("config dir")).fixture("create mod dir");
        fs::write(
            &config,
            serde_json::json!({
                "version": 1,
                "id": id,
                "package": package.display().to_string(),
                "source_root": source.display().to_string(),
                "enabled": true,
                "install_roots": [],
                "manual_payloads": [{
                    "path": "pkg.oiv",
                    "tool": "OpenIV",
                    "reason": "OpenIV package",
                }]
            })
            .to_string(),
        )
        .fixture("write fixture");
        configs.push(config);
    }
    let [alpha_config, beta_config] = configs.as_slice() else
    {
        panic!("expected the alpha and beta configs, got {configs:?}");
    };
    let profile = serde_json::json!({
        "version": 1,
        "name": "p",
        "mods": [
            {"id": "alpha", "enabled": true, "load_order": SAMPLE_FIRST_LOAD_ORDER, "config": alpha_config.display().to_string()},
            {"id": "beta", "enabled": true, "load_order": SAMPLE_NEXT_LOAD_ORDER, "config": beta_config.display().to_string()},
        ]
    });
    let profiles = state_directory(&root).join("profiles");
    fs::create_dir_all(&profiles).fixture("create profiles");
    fs::write(
        profiles.join("p.json"),
        serde_json::to_string_pretty(&profile).fixture("serialize profile"),
    )
    .fixture("write fixture");

    let report = suggest_step_choices(&root, "p").fixture("suggest");
    assert_eq!(report.shared, 1);
    assert_eq!(report.undecided, 1);
    assert_eq!(report.suggestions.first().fixture("one suggestion").suggested, "beta");

    let recorded =
        apply_step_suggestions(&root, "p", &report.suggestions).fixture("apply suggestions");
    assert_eq!(recorded, 1);
    let after = suggest_step_choices(&root, "p").fixture("suggest again");
    assert_eq!(after.undecided, 0);
    let decided = collect_manual_step_targets(&root, "p").fixture("read targets");
    assert_eq!(
        decided.targets.first().fixture("the decided target").chosen.as_deref(),
        Some("beta")
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}


/// Cases for `step_suggestions_pick_the_load_order_latest_provider`, declared apart from the logic that reads them.
fn step_suggestions_pick_the_load_order_latest_provider_cases() -> Vec<(&'static str, &'static str)>
{
    return vec![("alpha", "alpha.meta"), ("beta", "beta.meta")];
}
#[test]
fn stale_step_choices_are_reported()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-stale-choices-{}-{}",
        std::process::id(),
        unix_now()
    ));
    ensure_state(&root).fixture("create fixture");
    let mut profile = ProfileJson {
        name: "p".to_string(),
        ..Default::default()
    };
    let mut choices = serde_json::Map::new();
    choices.insert(
        "update/update.rpf::gone.meta".to_string(),
        serde_json::Value::String("alpha".to_string()),
    );
    profile.extra.insert(
        "step_choices".to_string(),
        serde_json::Value::Object(choices),
    );
    write_profile_json(&root, &profile).fixture("write fixture");
    let problems = stale_step_choices(&root, "p").fixture("check choices");
    assert_eq!(problems.len(), 1);
    assert!(problems
        .first()
        .fixture("one problem")
        .contains("names no shared external-tool target"));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn recorded_choices_attach_case_insensitively()
{
    let mut targets = vec![ManualStepTarget {
        target: "update/update.rpf::common/data/ai/weapons.meta".to_string(),
        providers: vec!["alpha".to_string(), "beta".to_string()],
        chosen: None,
    }];
    let mut choices = BTreeMap::new();
    choices.insert(
        "UPDATE/UPDATE.RPF::COMMON/DATA/AI/WEAPONS.META".to_string(),
        "beta".to_string(),
    );
    apply_step_choices(&mut targets, &choices);
    assert_eq!(targets.first().fixture("one target").chosen.as_deref(), Some("beta"));
}
