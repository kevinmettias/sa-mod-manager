//! Tests of language and translation folders as option groups: what selecting a language installs and what stays unselected.

use super::*;

pub(super) const SAMPLE_WIDE_FILE_COUNT: usize = 3;

#[test]
fn selecting_a_language_container_includes_its_children()
{
    let root = test_root("language_container");
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).expect("create fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let source = root.join("source");
    fs::create_dir_all(source.join("EN").join("Improved Streaming")).expect("create fixture");
    fs::create_dir_all(source.join("PT").join("Improved Streaming")).expect("create fixture");
    fs::write(
        source.join("EN").join("Improved Streaming").join("stream.asi"),
        b"asi",
    )
    .expect("write fixture");
    fs::write(
        source.join("PT").join("Improved Streaming").join("stream.asi"),
        b"asi",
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
    assert!(
        plan.operations.is_empty(),
        "no language is selected by default: {:?}",
        plan.operations
            .iter()
            .map(|operation| &operation.source_root)
            .collect::<Vec<_>>()
    );
    let mut english = options.clone();
    english.includes.insert("EN".to_string());
    let plan = build_install_plan(&report, &english);
    assert!(
        plan.operations
            .iter()
            .any(|operation| operation.source_root.contains("EN")),
        "selecting the container selects its child: {:?}",
        plan.operations
            .iter()
            .map(|operation| &operation.source_root)
            .collect::<Vec<_>>()
    );
    assert!(
        plan.operations
            .iter()
            .all(|operation| !operation.source_root.contains("PT")),
        "the other language stays unselected"
    );
    remove_directory_if_exists(&root)
        .expect("the test fixture is created before this assertion reads it");
}

#[test]
fn selecting_a_language_does_not_select_nested_settings_variants()
{
    let root = test_root("nested_settings_options");
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).expect("create fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let source = root.join("source");
    fs::create_dir_all(source.join("EN").join("PedSkills")).expect("create fixture");
    fs::create_dir_all(source.join("EN").join("(settings)").join("hard"))
        .expect("create fixture");
    fs::create_dir_all(source.join("EN").join("(settings)").join("soft"))
        .expect("create fixture");
    fs::write(source.join("EN").join("PedSkills").join("pedskills.asi"), b"asi")
        .expect("write fixture");
    fs::write(
        source.join("EN").join("(settings)").join("hard").join("pedskills.ini"),
        b"hard",
    )
    .expect("write fixture");
    fs::write(
        source.join("EN").join("(settings)").join("soft").join("pedskills.ini"),
        b"soft",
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
    options.includes.insert("EN".to_string());
    let plan = build_install_plan(&report, &options);
    assert!(
        plan.operations.iter().any(|operation| {
            operation.source_root.contains("PedSkills")
        }),
        "the language selection installs the payload: {:?}",
        plan.operations
            .iter()
            .map(|operation| &operation.source_root)
            .collect::<Vec<_>>()
    );
    assert!(
        plan.operations
            .iter()
            .all(|operation| !operation.source_root.contains("(settings)")),
        "nested settings choices stay unselected: {:?}",
        plan.operations
            .iter()
            .map(|operation| &operation.source_root)
            .collect::<Vec<_>>()
    );
    remove_directory_if_exists(&root)
        .expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_language_wrapper_around_the_named_folder_is_absorbed()
{
    let root = test_root("language_wrapper_folder");
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).expect("create fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let source = root.join("source");
    fs::create_dir_all(source.join("EN").join("Real Skybox").join("realskybox"))
        .expect("create fixture");
    fs::write(
        source.join("EN").join("Real Skybox").join("realskybox").join("a.dff"),
        b"model",
    )
    .expect("write fixture");
    fs::write(
        source.join("EN").join("Real Skybox").join("realskybox").join("b.txd"),
        b"tex",
    )
    .expect("write fixture");
    fs::write(source.join("EN").join("Real Skybox").join("real.asi"), b"asi")
        .expect("write fixture");
    fs::write(
        source.join("EN").join("Readme.txt"),
        "Installation:\nExtract the folder \"Real Skybox\" to your Modloader folder.\n",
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
    options.includes.insert("EN".to_string());
    let plan = build_install_plan(&report, &options);
    assert_eq!(
        plan.operations.len(),
        1,
        "the author's folder absorbs the wrapper's files: {:?}",
        plan.operations
            .iter()
            .map(|operation| (&operation.source_root, &operation.target_root))
            .collect::<Vec<_>>()
    );
    let operation = plan.operations.first().expect("one root");
    assert_eq!(operation.source_root, "EN/Real Skybox");
    assert!(
        operation
            .target_root
            .starts_with(game_root.join("modloader")),
        "the folder goes to ModLoader"
    );
    assert_eq!(operation.file_count, SAMPLE_WIDE_FILE_COUNT);
    remove_directory_if_exists(&root)
        .expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_translation_container_splits_into_per_language_roots()
{
    let root = test_root("translation_split");
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).expect("create fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let source = root.join("source");
    for folder in a_translation_container_splits_into_per_language_roots_cases()
    {
        fs::create_dir_all(source.join(folder)).expect("create fixture");
    }
    fs::write(source.join("(translation)/(en - default)/text.fxt"), b"EN").expect("write fixture");
    fs::write(source.join("(translation)/(pt-br)/text.fxt"), b"PT").expect("write fixture");
    fs::write(source.join("Main/thing.dff"), b"model").expect("write fixture");
    let report = analyze_package(&source, &game_root).expect("analyze fixture");
    assert!(
        report
            .option_groups
            .iter()
            .any(|option| option.ends_with("(en - default)")),
        "the English language folder is an option: {:?}",
        report.option_groups
    );
    assert!(
        report
            .option_groups
            .iter()
            .any(|option| option.ends_with("(pt-br)"))
    );
    let options = CommandOptions {
        game_root: game_root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let plan = build_install_plan(&report, &options);
    assert!(
        plan.operations
            .iter()
            .all(|operation| !operation.source_root.contains("translation")),
        "translations are skipped unless selected"
    );
    let mut selected = options.clone();
    selected
        .includes
        .insert("(translation)/(en - default)".to_string());
    let plan = build_install_plan(&report, &selected);
    let chosen = plan
        .operations
        .iter()
        .find(|operation| operation.source_root.contains("en - default"))
        .expect("the selected language installs");
    assert_eq!(
        chosen.target_root,
        game_root.join("CLEO").join("cleo_text"),
        "language text lands flat in cleo_text"
    );
    assert_eq!(chosen.file_count, 1);
    remove_directory_if_exists(&root)
        .expect("the test fixture is created before this assertion reads it");
}

/// Cases for `a_translation_container_splits_into_per_language_roots`, declared apart from the logic that reads them.
pub(super) fn a_translation_container_splits_into_per_language_roots_cases() -> Vec<&'static str>
{
    return vec!["(translation)/(en - default)", "(translation)/(pt-br)", "Main"];
}
