//! Tests that option, variant, platform and conditional content stays a selectable choice.

use super::*;

#[test]
fn a_bare_old_folder_is_an_optional_choice_not_default_content()
{
    assert_eq!(
        detect_option_group("(old)"),
        Some("(old)".to_string()),
        "an old-version folder is a choice"
    );
    assert_eq!(detect_option_group("Old"), Some("Old".to_string()));
    assert_eq!(
        detect_option_group("Old Versions"),
        None,
        "a versioned reference tree stays documentation, not an option"
    );
    assert_eq!(detect_option_group("Old Town Textures"), None);
}

#[test]
fn an_extract_here_wrapper_is_the_payload_not_an_extra()
{
    // "Extract to GTA SA folder" contains "extra". Read as an extras
    // option, it enclosed every candidate, so the whole mod was skipped
    // as an unselected option and imported with no install roots.
    assert_eq!(detect_option_group("Extract to GTA SA folder/CLEO/foo.cs"), None);
    assert_eq!(detect_option_group("Extracted/modloader/pack/a.dff"), None);
    assert_eq!(
        detect_option_group("Extras/CLEO/foo.cs"),
        Some("Extras".to_string()),
        "an extras folder is still a choice"
    );
    assert_eq!(
        detect_option_group("ExtraFiles/a.dff"),
        Some("ExtraFiles".to_string())
    );
}

#[test]
fn a_translation_container_is_an_optional_choice()
{
    assert_eq!(
        detect_option_group("(translation)"),
        Some("(translation)".to_string()),
        "language content is a choice, not default content"
    );
    assert_eq!(
        detect_option_group("Tradução"),
        Some("Tradução".to_string())
    );
    assert_eq!(
        detect_option_group("Translation Setup Guide.txt"),
        None,
        "a longer name is ordinary content"
    );
}

#[test]
fn a_parenthesized_quality_variant_is_a_selectable_option()
{
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-paren-variant-{}-{}",
        std::process::id(),
        crate::prelude::unix_now()
    ));
    let game = root.join("game");
    std::fs::create_dir_all(&game).expect("create fixture");
    std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
    let source = root.join("source");
    std::fs::create_dir_all(source.join("Main")).expect("create fixture");
    std::fs::create_dir_all(source.join("(low textures)")).expect("create fixture");
    std::fs::write(source.join("Main").join("x.txd"), b"high").expect("write fixture");
    std::fs::write(source.join("(low textures)").join("x.txd"), b"low")
        .expect("write fixture");
    std::fs::write(
        source.join("Readme.txt"),
        "Installation:\nExtract the folder \"Main\" to your Modloader folder.\n",
    )
    .expect("write fixture");
    let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
    assert!(
        report
            .option_groups
            .iter()
            .any(|option| option == "(low textures)"),
        "a parenthesized quality variant is a choice: {:?}",
        report.option_groups
    );
    let options = crate::prelude::CommandOptions {
        game_root: game.clone(),
        profile: "default".to_string(),
        includes: std::collections::BTreeSet::new(),
        excludes: std::collections::BTreeSet::new(),
        write_manifest: false,
    };
    let plan = crate::prelude::build_install_plan(&report, &options);
    assert!(
        plan.operations
            .iter()
            .all(|operation| !operation.source_root.contains("low textures")),
        "the variant does not overwrite the chosen quality by default: {:?}",
        plan.operations
            .iter()
            .map(|operation| &operation.source_root)
            .collect::<Vec<_>>()
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_multiplayer_platform_tree_is_a_choice()
{
    // A story-mode tree beside a "(For SAMP)" multiplayer tree: the
    // platform folder is a selectable option, not a second install.
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-platform-choice-{}-{}",
        std::process::id(),
        crate::prelude::unix_now()
    ));
    let game = root.join("game");
    std::fs::create_dir_all(&game).expect("create fixture");
    std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
    let source = root.join("pack");
    std::fs::create_dir_all(source.join("modloader").join("Story")).expect("create fixture");
    std::fs::write(source.join("modloader").join("Story").join("story.dat"), b"story")
        .expect("write fixture");
    std::fs::create_dir_all(source.join("(For SAMP)").join("modloader").join("SAMP"))
        .expect("create fixture");
    std::fs::write(
        source.join("(For SAMP)").join("modloader").join("SAMP").join("samp.dat"),
        b"samp",
    )
    .expect("write fixture");
    let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
    assert!(
        report
            .option_groups
            .iter()
            .any(|option| option.eq_ignore_ascii_case("(For SAMP)")),
        "the SAMP tree is an install-mode choice: {:?}",
        report.option_groups
    );
    let options = crate::prelude::CommandOptions {
        game_root: game.clone(),
        profile: "default".to_string(),
        includes: std::collections::BTreeSet::new(),
        excludes: std::collections::BTreeSet::new(),
        write_manifest: false,
    };
    let plan = crate::prelude::build_install_plan(&report, &options);
    assert!(
        plan.operations
            .iter()
            .all(|operation| !operation.source_root.contains("(For SAMP)")),
        "the multiplayer tree is not installed by default: {:?}",
        plan.operations
            .iter()
            .map(|operation| &operation.source_root)
            .collect::<Vec<_>>()
    );
    assert!(
        plan.operations
            .iter()
            .any(|operation| operation.source_root.contains("Story")),
        "the story-mode payload installs: {:?}",
        plan.operations
            .iter()
            .map(|operation| &operation.source_root)
            .collect::<Vec<_>>()
    );
    std::fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_payload_with_inner_choices_installs_its_other_content()
{
    // A payload folder that contains option folders must keep installing its
    // non-option content; the options stay selectable and unselected ones
    // are left out (not skipped with the whole payload).
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-inner-choices-{}-{}",
        std::process::id(),
        crate::prelude::unix_now()
    ));
    let game = root.join("game");
    std::fs::create_dir_all(&game).expect("create fixture");
    std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
    let source = root.join("pack");
    for (folder, file, body) in a_payload_with_inner_choices_installs_its_other_content_cases()
    {
        let dir = source.join("Pack").join(folder);
        std::fs::create_dir_all(&dir).expect("create fixture");
        std::fs::write(dir.join(file), body).expect("write fixture");
    }
    std::fs::write(source.join("Pack").join("tool.asi"), b"asi").expect("write fixture");
    let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
    assert!(
        report
            .option_groups
            .iter()
            .any(|option| option.ends_with("Option 1")),
        "the inner choices are options: {:?}",
        report.option_groups
    );
    let mut options = crate::prelude::CommandOptions {
        game_root: game.clone(),
        profile: "default".to_string(),
        includes: std::collections::BTreeSet::new(),
        excludes: std::collections::BTreeSet::new(),
        write_manifest: false,
    };
    let default_plan = crate::prelude::build_install_plan(&report, &options);
    let sources: Vec<&str> = default_plan
        .operations
        .iter()
        .map(|operation| operation.source_root.as_str())
        .collect();
    assert!(sources.contains(&"Pack/Base"), "base content installs: {sources:?}");
    assert!(sources.contains(&"Pack/tool.asi"), "the ASI installs: {sources:?}");
    assert!(
        default_plan
            .operations
            .iter()
            .all(|operation| !operation.source_root.contains("Choices")),
        "an unchosen option is not installed: {sources:?}"
    );
    options
        .includes
        .insert("Pack/Choices/Option 2".to_string());
    let plan = crate::prelude::build_install_plan(&report, &options);
    assert!(
        plan.operations
            .iter()
            .any(|operation| operation.source_root == "Pack/Choices/Option 2"),
        "the chosen option installs: {:?}",
        plan.operations
            .iter()
            .map(|operation| &operation.source_root)
            .collect::<Vec<_>>()
    );
    std::fs::remove_dir_all(&root).expect("remove fixture");
}

/// Cases for `a_payload_with_inner_choices_installs_its_other_content`, declared apart from the logic that reads them.
fn a_payload_with_inner_choices_installs_its_other_content_cases() -> Vec<(&'static str, &'static str, &'static str)>
{
    return vec![ ("Base", "a.dat", "base"), ("Choices/Option 1", "a.txt", "one"), ("Choices/Option 2", "a.txt", "two"),];
}

#[test]
fn a_payload_folder_that_asks_for_a_version_installs_only_the_choice()
{
    // "Choose the version that is best for you, and place the folder
    // \"Pack\" inside modloader" names a choice inside the folder; the
    // default installs neither version and an include picks one.
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-nested-choice-{}-{}",
        std::process::id(),
        crate::prelude::unix_now()
    ));
    let game = root.join("game");
    std::fs::create_dir_all(&game).expect("create fixture");
    std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
    let source = root.join("pack");
    for version in a_payload_folder_that_asks_for_a_version_installs_only_the_choice_cases()
    {
        let folder = source
            .join("Pack")
            .join("Mobile")
            .join(version);
        std::fs::create_dir_all(&folder).expect("create fixture");
        std::fs::write(folder.join("bottle.txd"), version).expect("write fixture");
    }
    std::fs::write(
        source.join("Readme.txt"),
        "Choose the version that is best for you, and place the folder \"Pack\" inside modloader.
",
    )
    .expect("write fixture");
    let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
    assert!(
        report
            .option_groups
            .iter()
            .any(|option| option.ends_with("HD Version")),
        "the nested versions stay options: {:?}",
        report.option_groups
    );
    let mut options = crate::prelude::CommandOptions {
        game_root: game.clone(),
        profile: "default".to_string(),
        includes: std::collections::BTreeSet::new(),
        excludes: std::collections::BTreeSet::new(),
        write_manifest: false,
    };
    let default_plan = crate::prelude::build_install_plan(&report, &options);
    assert!(
        default_plan.operations.is_empty(),
        "the unchosen payload is not installed: {:?}",
        default_plan
            .operations
            .iter()
            .map(|operation| &operation.source_root)
            .collect::<Vec<_>>()
    );
    options
        .includes
        .insert("Pack/Mobile/HD Version".to_string());
    let plan = crate::prelude::build_install_plan(&report, &options);
    let loader = game
        .join("modloader")
        .join(crate::settings::modloader_folder_name(&plan.package_id));
    assert!(
        plan.operations.iter().any(|operation| operation.source_root
            == "Pack/Mobile/HD Version"
            && operation.target_root == loader),
        "the chosen version installs into the loader tree: {:?}",
        plan.operations
            .iter()
            .map(|operation| (&operation.source_root, &operation.target_root))
            .collect::<Vec<_>>()
    );
    std::fs::remove_dir_all(&root).expect("remove fixture");
}

/// Cases for `a_payload_folder_that_asks_for_a_version_installs_only_the_choice`, declared apart from the logic that reads them.
fn a_payload_folder_that_asks_for_a_version_installs_only_the_choice_cases() -> Vec<&'static str>
{
    return vec!["HD Version", "SD Version"];
}

#[test]
fn a_conditional_copy_line_offers_optional_content()
{
    // "If you need a trainer then copy NativeTrainer.asi as well" offers an
    // optional file; it is not a missing dependency. Support prose with no
    // copy verb stays out of the optional path.
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-conditional-copy-{}-{}",
        std::process::id(),
        crate::prelude::unix_now()
    ));
    let game = root.join("game");
    std::fs::create_dir_all(&game).expect("create fixture");
    std::fs::write(game.join("GTA5.exe"), b"exe").expect("write fixture");
    let source = root.join("ScriptHookV");
    std::fs::create_dir_all(source.join("bin")).expect("create fixture");
    for name in a_conditional_copy_line_offers_optional_content_cases()
    {
        std::fs::write(source.join("bin").join(name), b"file").expect("write fixture");
    }
    std::fs::write(
        source.join("Readme.txt"),
        "Installation:
1. Copy ScriptHookV.dll to the game's main folder.
2. If you need a trainer then copy NativeTrainer.asi as well.
3. If you need help, message me on twitter.
4. If you are having this problem, copy PatchFile.dat to the game folder.
",
    )
    .expect("write fixture");
    let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
    let trainer = report
        .readme_instructions
        .iter()
        .find(|instruction| instruction.text.to_ascii_lowercase().contains("trainer"))
        .expect("the conditional line is recorded");
    assert_eq!(trainer.action, crate::prelude::ReadmeAction::ConditionalCopy);
    assert!(
        trainer
            .source
            .as_deref()
            .is_some_and(|source| source.ends_with("NativeTrainer.asi")),
        "the optional file is the source: {:?}",
        trainer.source
    );
    assert!(
        report.readme_instructions.iter().all(|instruction| {
            !instruction.text.to_ascii_lowercase().contains("need help")
                || instruction.action == crate::prelude::ReadmeAction::Requires
        }),
        "support prose is not optional install content"
    );
    let symptom = report
        .readme_instructions
        .iter()
        .find(|instruction| instruction.text.to_ascii_lowercase().contains("having this problem"))
        .expect("the symptom-gated line is recorded");
    assert_eq!(symptom.action, crate::prelude::ReadmeAction::ConditionalCopy);
    assert!(
        symptom
            .source
            .as_deref()
            .is_some_and(|source| source.ends_with("PatchFile.dat")),
        "the conditional patch is the optional source: {:?}",
        symptom.source
    );
    assert!(
        report
            .conditional_sources
            .iter()
            .any(|source| source.ends_with("PatchFile.dat")),
        "the conditional source is offered to the profile: {:?}",
        report.conditional_sources
    );
    let default_options = crate::prelude::CommandOptions {
        game_root: game.clone(),
        profile: "default".to_string(),
        includes: std::collections::BTreeSet::new(),
        excludes: std::collections::BTreeSet::new(),
        write_manifest: false,
    };
    let default_plan = crate::prelude::build_install_plan(&report, &default_options);
    assert!(
        default_plan
            .operations
            .iter()
            .all(|operation| !operation.source_root.ends_with("PatchFile.dat")),
        "a conditional copy is never installed by default: {:?}",
        default_plan
            .operations
            .iter()
            .map(|operation| &operation.source_root)
            .collect::<Vec<_>>()
    );
    let mut included = default_options.clone();
    included
        .includes
        .insert("bin/PatchFile.dat".to_string());
    let opt_in = crate::prelude::build_install_plan(&report, &included);
    let patch = opt_in
        .operations
        .iter()
        .find(|operation| operation.source_root.ends_with("PatchFile.dat"))
        .expect("including the source installs the conditional copy");
    assert_eq!(patch.target_root, game);
    assert!(patch.optional, "the included conditional root stays optional");
    std::fs::remove_dir_all(&root).expect("remove fixture");
}

/// Cases for `a_conditional_copy_line_offers_optional_content`, declared apart from the logic that reads them.
fn a_conditional_copy_line_offers_optional_content_cases() -> Vec<&'static str>
{
    return vec!["ScriptHookV.dll", "dinput8.dll", "NativeTrainer.asi", "PatchFile.dat"];
}
