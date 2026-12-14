//! Command-line argument handling, run through the real binary against temp
//! folders.

mod harness;

use std::fs;

use harness::*;

#[test]
fn game_inspects_the_folder_it_is_given()
{
    // `game [game-root]` took its first argument to check it for the
    // `version` subcommand and dropped it, so `game <folder>` inspected the
    // configured default game instead of the folder given, without a word.
    let root = temp_root("game-positional");
    let game = root.join("Game Folder");
    fs::create_dir_all(game.join("CLEO")).expect("create fixture");
    fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
    let game_arg = game.display().to_string();

    let output = run(&root, &["game", &game_arg]);

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(&format!("game: {game_arg}")), "{stdout}");
    fs::remove_dir_all(&root).expect("remove fixture");
}
