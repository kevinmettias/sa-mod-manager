//! Tests that `--game` normalization names the folder the game runs from and refuses a folder that does not exist.

#[test]
fn every_game_flag_names_the_folder_the_game_runs_from()
{
    use crate::prelude::*;
    let wrapper = env::temp_dir().join(format!(
        "sa-mod-manager-game-flag-wrapper-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let inner = wrapper.join("GTAIV");
    fs::create_dir_all(&inner).fixture("create fixture");
    fs::write(inner.join("GTAIV.exe"), b"exe").fixture("write fixture");
    let plain = wrapper.join("not-a-game");
    fs::create_dir_all(&plain).fixture("create a folder that is no install");
    let mut arguments = vec![
        "deploy".to_string(),
        "--game".to_string(),
        wrapper.display().to_string(),
        "--game".to_string(),
        plain.display().to_string(),
    ];
    super::normalize_game_flag_arguments(&mut arguments).fixture("both folders exist");
    assert_eq!(arguments.get(super::SECOND_ARGUMENT_INDEX), Some(&inner.display().to_string()));
    assert_eq!(arguments.get(super::FOURTH_ARGUMENT_INDEX), Some(&plain.display().to_string()), "a non-install is left as given");
    let mut mistyped = vec!["profiles".to_string(), "--game".to_string(), wrapper.join("missing").display().to_string()];
    assert!(super::normalize_game_flag_arguments(&mut mistyped).is_err(), "a folder that does not exist is refused");
    fs::remove_dir_all(&wrapper).fixture("remove fixture");
}
