//! Tests that a file a readme says to copy only if needed is a selectable option, not default content.

use crate::prelude::{CommandOptions, analyze_package, build_install_plan, unix_now};
use std::collections::BTreeSet;
use std::fs;


/// "If you need a trainer then copy NativeTrainer.asi as well" offers a
/// component: it is an option, not an obligation, and selecting it installs it.
#[test]
fn a_conditional_file_is_a_selectable_option()
{
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-conditional-option-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let game = root.join("game");
    fs::create_dir_all(&game).expect("create fixture");
    fs::write(game.join("GTA5.exe"), b"exe").expect("write fixture");
    let source = root.join("ScriptHookV");
    fs::create_dir_all(source.join("bin")).expect("create fixture");
    for name in a_conditional_file_is_a_selectable_option_cases()
    {
        fs::write(source.join("bin").join(name), b"file").expect("write fixture");
    }
    fs::write(
        source.join("Readme.txt"),
        "Installation:\n1. Copy ScriptHookV.dll to the game's main folder.\n2. If you need a trainer then copy NativeTrainer.asi as well.\n",
    )
    .expect("write fixture");
    let report = analyze_package(&source, &game).expect("analyze fixture");
    assert!(
        report
            .option_groups
            .iter()
            .any(|option| option.ends_with("NativeTrainer.asi")),
        "the conditional file is an option: {:?}",
        report.option_groups
    );
    let mut options = CommandOptions {
        game_root: game.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let default_plan = build_install_plan(&report, &options);
    assert!(
        default_plan
            .operations
            .iter()
            .all(|operation| !operation.source_root.ends_with("NativeTrainer.asi")),
        "the optional file does not install unasked"
    );
    options
        .includes
        .insert("bin/NativeTrainer.asi".to_string());
    let selected = build_install_plan(&report, &options);
    let trainer = selected
        .operations
        .iter()
        .find(|operation| operation.source_root.ends_with("NativeTrainer.asi"))
        .expect("the selected option installs");
    assert!(trainer.optional, "a conditional root stays optional");
    assert_eq!(trainer.target_root, game);
    fs::remove_dir_all(&root).expect("remove fixture");
}


/// Cases for `a_conditional_file_is_a_selectable_option`, declared apart from the logic that reads them.
fn a_conditional_file_is_a_selectable_option_cases() -> Vec<&'static str>
{
    return vec!["ScriptHookV.dll", "dinput8.dll", "NativeTrainer.asi"];
}