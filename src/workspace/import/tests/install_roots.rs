//! Tests of how readme instructions and option folders shape a package's install roots and the order they apply in.

use super::*;

pub(super) const SAMPLE_FILE_COUNT: usize = 2;

#[test]
fn a_named_folder_root_collapses_its_own_split_operation()
{
    let root = test_root("folder_root_split");
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).expect("create fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let source = root.join("source");
    fs::create_dir_all(source.join("Main").join("CLEO")).expect("create fixture");
    fs::write(source.join("Main").join("model.dff"), b"model").expect("write fixture");
    fs::write(source.join("Main").join("CLEO").join("script.cs"), b"script")
        .expect("write fixture");
    fs::write(
        source.join("Readme.txt"),
        "Installation:\nExtract the folder \"Main\" to your Modloader folder.\n",
    )
    .expect("write fixture");
    let report = analyze_package(&source, &game_root).expect("analyze fixture");
    let options = CommandOptions {
        game_root: game_root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let plan = build_install_plan(&report, &options);
    assert_eq!(
        plan.operations.len(),
        1,
        "the author's folder is one root: {:?}",
        plan.operations
            .iter()
            .map(|operation| (&operation.source_root, &operation.target_root))
            .collect::<Vec<_>>()
    );
    let operation = plan.operations.first().expect("one root");
    assert_eq!(operation.source_root, "Main");
    assert!(
        operation
            .target_root
            .starts_with(game_root.join("modloader")),
        "the folder goes to ModLoader as the readme says"
    );
    assert_eq!(operation.file_count, SAMPLE_FILE_COUNT);
    remove_directory_if_exists(&root)
        .expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_multi_loader_sentence_installs_each_loader_tree_whole()
{
    let root = test_root("multi_loader_roots");
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).expect("create fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let source = root.join("source");
    fs::create_dir_all(source.join("CLEO").join("Urbanize").join("CS")).expect("create fixture");
    fs::create_dir_all(source.join("modloader").join("Urbanize")).expect("create fixture");
    fs::write(
        source.join("CLEO").join("Urbanize").join("CS").join("a.cs"),
        b"script",
    )
    .expect("write fixture");
    fs::write(
        source.join("modloader").join("Urbanize").join("b.dat"),
        b"data",
    )
    .expect("write fixture");
    fs::write(
        source.join("Readme.txt"),
        "Installation:\nExtract the \"CLEO\" and \"modloader\" folders to your GTA SA folder.\n",
    )
    .expect("write fixture");
    let report = analyze_package(&source, &game_root).expect("analyze fixture");
    let options = CommandOptions {
        game_root: game_root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let plan = build_install_plan(&report, &options);
    let sources = plan
        .operations
        .iter()
        .map(|operation| operation.source_root.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        sources,
        vec!["CLEO", "modloader"],
        "each loader folder is one whole root: {:?}",
        plan.operations
            .iter()
            .map(|operation| (&operation.source_root, &operation.target_root))
            .collect::<Vec<_>>()
    );
    assert!(
        plan.operations.first().expect("the CLEO root").target_root.ends_with("CLEO"),
        "the CLEO tree stays under CLEO/"
    );
    assert!(
        plan.operations
            .get(1)
            .expect("the modloader root")
            .target_root
            .starts_with(game_root.join("modloader")),
        "the modloader tree stays under modloader/"
    );
    remove_directory_if_exists(&root)
        .expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_quoted_alternative_keeps_the_option_grouping()
{
    let root = test_root("quoted_alternative_options");
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).expect("create fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let source = root.join("source");
    fs::create_dir_all(source.join("Waxed")).expect("create fixture");
    fs::create_dir_all(source.join("Pubic")).expect("create fixture");
    fs::write(source.join("Waxed").join("same.txd"), b"waxed").expect("write fixture");
    fs::write(source.join("Pubic").join("same.txd"), b"pubic").expect("write fixture");
    fs::write(
        source.join("Readme.txt"),
        "Installation:\nExtract the \"Waxed\" or \"Pubic\" folder to your Modloader folder.\n",
    )
    .expect("write fixture");
    let report = analyze_package(&source, &game_root).expect("analyze fixture");
    assert!(
        report.option_groups.iter().any(|option| option == "Waxed"),
        "\"or\" alternatives stay options: {:?}",
        report.option_groups
    );
    assert!(
        report.option_groups.iter().any(|option| option == "Pubic"),
        "\"or\" alternatives stay options: {:?}",
        report.option_groups
    );
    remove_directory_if_exists(&root)
        .expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_settings_variant_mirrors_the_loader_tree_and_applies_last()
{
    let root = test_root("settings_variant_mirror");
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).expect("create fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let source = root.join("source");
    fs::create_dir_all(source.join("CLEO").join("Urbanize")).expect("create fixture");
    fs::create_dir_all(
        source
            .join("(settings)")
            .join("2- Medium (default)")
            .join("CLEO")
            .join("Urbanize"),
    )
    .expect("create fixture");
    fs::write(
        source.join("CLEO").join("Urbanize").join("Urbanize.ini"),
        b"base",
    )
    .expect("write fixture");
    fs::write(
        source.join("CLEO").join("Urbanize").join("Urbanize.cs"),
        b"script",
    )
    .expect("write fixture");
    fs::write(
        source
            .join("(settings)")
            .join("2- Medium (default)")
            .join("CLEO")
            .join("Urbanize")
            .join("Urbanize.ini"),
        b"medium",
    )
    .expect("write fixture");
    fs::write(
        source.join("Readme.txt"),
        "Installation:\nExtract the \"CLEO\" folder to your GTA SA folder.\n",
    )
    .expect("write fixture");
    let report = analyze_package(&source, &game_root).expect("analyze fixture");
    let mut options = CommandOptions {
        game_root: game_root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    options
        .includes
        .insert("(settings)/2- Medium (default)".to_string());
    let plan = build_install_plan(&report, &options);
    let base = plan
        .operations
        .iter()
        .position(|operation| operation.source_root == "CLEO")
        .expect("the CLEO tree installs");
    let variant = plan
        .operations
        .iter()
        .position(|operation| {
            operation.source_root.ends_with("/CLEO")
                && operation.source_root.contains("(settings)")
        })
        .expect("the settings variant installs");
    assert!(
        base < variant,
        "the variant copies after the base so its ini wins: {:?}",
        plan.operations
            .iter()
            .map(|operation| (&operation.source_root, &operation.target_root))
            .collect::<Vec<_>>()
    );
    assert!(
        plan.operations
            .get(variant)
            .expect("the settings variant installs")
            .target_root
            .ends_with("CLEO"),
        "the mirrored tree keeps the CLEO target"
    );
    remove_directory_if_exists(&root)
        .expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_selected_overlay_applies_after_the_pack_it_overlays()
{
    let root = test_root("overlay_order");
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).expect("create fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let source = root.join("source");
    fs::create_dir_all(source.join("Base")).expect("create fixture");
    fs::create_dir_all(source.join("Alt")).expect("create fixture");
    for file in a_selected_overlay_applies_after_the_pack_it_overlays_cases()
    {
        fs::write(source.join("Base").join(file), b"base").expect("write fixture");
    }
    for file in a_selected_overlay_applies_after_the_pack_it_overlays_cases_2()
    {
        fs::write(source.join("Alt").join(file), b"alt").expect("write fixture");
    }
    let report = analyze_package(&source, &game_root).expect("analyze fixture");
    let mut options = CommandOptions {
        game_root: game_root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    options.includes.insert("Base".to_string());
    options.includes.insert("Alt".to_string());
    let plan = build_install_plan(&report, &options);
    let position = |source: &str| {
        return plan
            .operations
            .iter()
            .position(|operation| operation.source_root.eq_ignore_ascii_case(source))
            // a panic here is the test's failure signal, and a failed assertion has no caller to recover
            .unwrap_or_else(|| panic!("no operation for {source}"));
    };
    assert!(
        position("Base") < position("Alt"),
        "the chosen overlay must copy after the base so its shared file wins: {:?}",
        plan.operations
            .iter()
            .map(|operation| &operation.source_root)
            .collect::<Vec<_>>()
    );
    // `install --permanent` orders the plan for apply; that must keep the
    // overlay after its base too.
    let mut plan = plan;
    crate::planning::sort_operations_for_apply(&mut plan);
    let applied = |source: &str| {
        return plan
            .operations
            .iter()
            .position(|operation| operation.source_root.eq_ignore_ascii_case(source))
            // a panic here is the test's failure signal, and a failed assertion has no caller to recover
            .unwrap_or_else(|| panic!("no operation for {source}"));
    };
    assert!(
        applied("Base") < applied("Alt"),
        "apply ordering must not move the overlay before its base: {:?}",
        plan.operations
            .iter()
            .map(|operation| &operation.source_root)
            .collect::<Vec<_>>()
    );
    remove_directory_if_exists(&root)
        .expect("the test fixture is created before this assertion reads it");
}

/// Cases for `a_selected_overlay_applies_after_the_pack_it_overlays`, declared apart from the logic that reads them.
pub(super) fn a_selected_overlay_applies_after_the_pack_it_overlays_cases() -> Vec<&'static str>
{
    return vec!["a.txd", "b.txd", "c.txd"];
}

/// Cases for `a_selected_overlay_applies_after_the_pack_it_overlays`, declared apart from the logic that reads them.
pub(super) fn a_selected_overlay_applies_after_the_pack_it_overlays_cases_2() -> Vec<&'static str>
{
    return vec!["a.txd", "d.txd"];
}
