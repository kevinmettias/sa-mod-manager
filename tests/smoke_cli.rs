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

#[test]
fn a_preset_mix_never_writes_over_the_preset_it_reads()
{
    // `preset mix base overlay --output base` replaced the base preset in
    // place, with no backup: a ReShade preset mixed "into itself" lost its
    // original values. Naming the overlay as the output lost every overlay
    // setting the mix did not pick. A derived file goes to a new path.
    let root = temp_root("preset-mix-over-input");
    fs::create_dir_all(&root).expect("create fixture");
    let base = root.join("Base.ini");
    let overlay = root.join("Overlay.ini");
    fs::write(&base, "[Effect]\nStrength=1\n").expect("write base");
    fs::write(&overlay, "[Effect]\nStrength=2\nRadius=5\n").expect("write overlay");
    let base_arg = base.display().to_string();
    let overlay_arg = overlay.display().to_string();

    for output in [base.display().to_string(), overlay.display().to_string().to_uppercase()]
    {
        let ran = run_failing(&root, &["preset", "mix", &base_arg, &overlay_arg, "--output", &output]);
        assert!(!ran.status.success(), "writing over {output} is refused");
    }

    assert_eq!(fs::read_to_string(&base).expect("read base"), "[Effect]\nStrength=1\n");
    assert_eq!(fs::read_to_string(&overlay).expect("read overlay"), "[Effect]\nStrength=2\nRadius=5\n");
    fs::remove_dir_all(&root).expect("remove fixture");
}
