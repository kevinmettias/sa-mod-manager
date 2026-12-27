//! Tests for sibling folders sharing payload files: alternatives, overlays, presets and edition trees.

use super::*;

#[test]
fn sibling_folders_holding_the_same_files_are_a_choice()
{
    // `Pack/Chrome/wheels.dff` beside `Pack/Black/wheels.dff` are two
    // versions of one model. Only folders whose names marked a variant
    // (`Option`, `2K`/`4K`, `x86`/`x64`) were a choice; these installed
    // together into one ModLoader folder, where both copies load and which
    // one shows is chance. A readme's "copy Chrome or Black" picked
    // Chrome without offering Black. Folders that only share a readme, or
    // a data file ModLoader merges, are not versions of each other.
    let root = test_root("identical_sibling_folders");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let cases = [
        (
            "wheels.zip",
            vec![("Pack/Chrome/wheels.dff", "a"), ("Pack/Black/wheels.dff", "b"), ("Pack/body.dff", "c")],
            vec!["Pack/Black", "Pack/Chrome"],
        ),
        (
            "cars.zip",
            vec![
                ("Pack/CarA/a.dff", "a"),
                ("Pack/CarA/readme.txt", "car a"),
                ("Pack/CarB/b.dff", "b"),
                ("Pack/CarB/readme.txt", "car b"),
            ],
            Vec::new(),
        ),
        (
            "handling.zip",
            vec![("Pack/Sport/handling.cfg", "s"), ("Pack/Drift/handling.cfg", "d")],
            Vec::new(),
        ),
    ];
    for (name, files, choice) in cases
    {
        let package = root.join(name);
        write_zip_package(&package, &files);

        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");

        let options: Vec<&str> = report.option_groups.iter().map(String::as_str).collect();
        assert_eq!(options, choice, "{name}");
    }
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_package_of_several_graphics_presets_offers_each_as_a_choice()
{
    // Several ENB or ReShade presets in one package (`Preset Day/`,
    // `Preset Night/`) ship the same file names; they were left out of
    // automatic placement as variants "the option system chooses
    // between", but no option installed anything: choosing `Preset Night`
    // planned nothing, and two ReShade presets were not even offered.
    let root = test_root("graphics_presets");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let cases: Vec<(&str, &[(&str, &str)], &str, &str)> = vec![
        (
            "Enb.zip",
            &[
                ("Pack/Preset Day/enbseries.ini", "[day]"),
                ("Pack/Preset Day/enblocal.ini", "[local]"),
                ("Pack/Preset Day/enbseries/enbeffect.fx.ini", "day effect"),
                ("Pack/Preset Night/enbseries.ini", "[night]"),
                ("Pack/Preset Night/enblocal.ini", "[local]"),
                ("Pack/Preset Night/enbseries/enbeffect.fx.ini", "night effect"),
            ],
            "Pack/Preset Day",
            "Pack/Preset Night",
        ),
        (
            "ReShade.zip",
            &[
                ("Pack/Realistic/ReShade.ini", "[realistic]"),
                ("Pack/Realistic/Realistic.ini", "[preset]"),
                ("Pack/Vivid/ReShade.ini", "[vivid]"),
                ("Pack/Vivid/Vivid.ini", "[preset]"),
            ],
            "Pack/Realistic",
            "Pack/Vivid",
        ),
    ];
    for (name, files, first, second) in cases
    {
        let package = root.join(name);
        write_zip_package(&package, files);
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        for preset in [first, second]
        {
            assert!(report.option_groups.iter().any(|group| group == preset), "{name}: {preset} is offered: {:?}", report.option_groups);
        }
        let plan_with = |includes: BTreeSet<String>| {
            let options = CommandOptions {
                game_root: root.clone(),
                profile: "default".to_string(),
                includes,
                excludes: BTreeSet::new(),
                write_manifest: false,
            };
            return build_install_plan(&report, &options);
        };
        assert!(plan_with(BTreeSet::new()).operations.is_empty(), "{name}: no preset is chosen for the user");
        let chosen = plan_with([second.to_string()].into_iter().collect());
        let sources: Vec<&str> = chosen.operations.iter().map(|operation| operation.source_root.as_str()).collect();
        assert_eq!(sources, vec![second], "{name}: the chosen preset installs");
        assert!(
            chosen.operations.iter().all(|operation| operation.target_root == root),
            "{name}: beside the game executable"
        );
    }
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn folders_shipping_the_same_file_names_are_alternatives()
{
    let roots = BTreeMap::from([
        (
            crate::prelude::CandidateRootKey::for_source(
                "a".to_string(),
                crate::prelude::TargetStrategy::MODS_FOLDER,
                None,
            ),
            shared_candidate("Main Files/common", &["handling.cfg"]),
        ),
        (
            crate::prelude::CandidateRootKey::for_source(
                "b".to_string(),
                crate::prelude::TargetStrategy::MODS_FOLDER,
                None,
            ),
            shared_candidate("Minimal Edition/common", &["handling.cfg"]),
        ),
        (
            crate::prelude::CandidateRootKey::for_source(
                "c".to_string(),
                crate::prelude::TargetStrategy::MODS_FOLDER,
                None,
            ),
            shared_candidate("IV/common", &["handling.cfg"]),
        ),
    ]);

    let mut state = EntryClassificationState::default();
    super::super::super::mark_shared_payload_options(&roots, &["iv"], &[], &mut state);

    assert!(state.option_roots.contains("Main Files/common"));
    // A candidate inside a marked family folder is represented by the
    // family folder itself, so one include covers its whole tree.
    assert!(state.option_roots.contains("Minimal Edition"));
    assert!(
        !state.option_roots.contains("IV/common"),
        "adapter variant folders are cumulative, not alternatives"
    );
    assert!(
        state
            .context_hints
            .iter()
            .any(|hint| hint.contains("alternatives"))
    );
}

#[test]
fn a_file_name_subset_is_an_overlay_unless_it_names_an_edition()
{
    let overlay = BTreeMap::from([
        (
            crate::prelude::CandidateRootKey::for_source(
                "main".to_string(),
                crate::prelude::TargetStrategy::MODS_FOLDER,
                None,
            ),
            shared_candidate("Storyline Improvement", &["a.txd", "b.txd", "c.txd"]),
        ),
        (
            crate::prelude::CandidateRootKey::for_source(
                "bonus".to_string(),
                crate::prelude::TargetStrategy::MODS_FOLDER,
                None,
            ),
            shared_candidate(".Bonus/Upscaled", &["a.txd", "b.txd"]),
        ),
    ]);
    let mut state = EntryClassificationState::default();
    super::super::super::mark_shared_payload_options(&overlay, &[], &[], &mut state);
    assert!(!state.option_roots.contains(".Bonus"));
    let editions = BTreeMap::from([
        (
            crate::prelude::CandidateRootKey::for_source(
                "main".to_string(),
                crate::prelude::TargetStrategy::MODS_FOLDER,
                None,
            ),
            shared_candidate("Main Files/common", &["a.txd", "b.txd", "c.txd"]),
        ),
        (
            crate::prelude::CandidateRootKey::for_source(
                "edition".to_string(),
                crate::prelude::TargetStrategy::MODS_FOLDER,
                None,
            ),
            shared_candidate("Minimal Edition/common", &["a.txd"]),
        ),
    ]);
    let mut edition = EntryClassificationState::default();
    super::super::super::mark_shared_payload_options(&editions, &[], &[], &mut edition);
    assert!(
        edition.option_roots.contains("Minimal Edition"),
        "a reduced edition is an alternative, not an overlay"
    );
}

pub(in crate::planning::analysis::tests) fn shared_candidate(source: &str, files: &[&str]) -> InstallCandidate
{
    return InstallCandidate {
        source_root: source.to_string(),
        target_strategy: "modloader/<mod>".to_string(),
        target: crate::prelude::TargetStrategy::MODS_FOLDER,
        package_component: None,
        file_count: files.len(),
        total_bytes: 1,
        component_paths: BTreeSet::new(),
        notes: BTreeSet::new(),
        file_paths: files
            .iter()
            .map(|file| format!("{source}/{file}"))
            .collect(),
    };
}

#[test]
fn episode_overlay_trees_are_not_alternatives()
{
    let root = test_root("episode_overlays");
    fs::write(root.join("GTAIV.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("console-hud.zip");
    write_zip_package(
        &package,
        &[
            ("update/common/data/hud.dat", "hud"),
            ("update/TBoGT/common/data/hud.dat", "hud"),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    assert!(
        report.option_groups.is_empty(),
        "base and episode overlays are cumulative, not choices: {:?}",
        report.option_groups
    );
    assert_eq!(report.install_candidates.len(), SAMPLE_TWO_02);
    remove_directory_if_exists(&root)
        .expect("the test fixture is created before this assertion reads it");
}

#[test]
fn edition_folders_inside_an_option_are_one_choice_with_cumulative_episodes()
{
    let root = test_root("edition_family");
    fs::write(root.join("GTAIV.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("extra.zip");
    write_zip_package(
        &package,
        &[
            ("Additional options/Filters/IV/pc/data/x.dat", "iv"),
            ("Additional options/Filters/EFLC/TLAD/common/data/x.dat", "tlad"),
            ("Additional options/Filters/EFLC/TBoGT/common/data/x.dat", "tbogt"),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let has = |suffix: &str| {
        report
            .option_groups
            .iter()
            .any(|option| option.ends_with(suffix))
    };
    assert!(has("Filters/IV"), "{:?}", report.option_groups);
    assert!(has("Filters/EFLC"), "{:?}", report.option_groups);
    assert!(
        !report
            .option_groups
            .iter()
            .any(|option| option.contains("TLAD") || option.contains("TBoGT")),
        "episode trees inside an edition are cumulative: {:?}",
        report.option_groups
    );
    remove_directory_if_exists(&root)
        .expect("the test fixture is created before this assertion reads it");
}
