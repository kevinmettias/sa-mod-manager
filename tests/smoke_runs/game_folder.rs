//! Where the game folder is: given relatively, moved with its mods, or mistyped.

use std::fs;
use super::*;

#[test]
fn a_run_prepared_with_a_relative_game_folder_cleans_up_from_anywhere()
{
    // `--game .` typed in the game folder reached the journal as typed, so the
    // run recorded `.\modloader\...` destinations. Cleaning it up from any
    // other folder (the UI, a shortcut, another terminal) read them against
    // that folder and refused ("destination escapes game root"), leaving the
    // mod in the game.
    let root = temp_root("relative-game");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", "."]);
    let source = root.join("sources").join("relative");
    make_payload(&source, "relative.txt");
    write_mod_config(&root, "relative", &source, "modloader/Relative", "modloader");
    let config = root
        .join(".sa-mod-manager")
        .join("mods")
        .join("relative")
        .join("mod.json");
    write_profile(&root, "relative", "relative", &config);

    run(&root, &["prepare-run", "relative", "--game", "."]);
    let deployed = root.join("modloader").join("Relative").join("relative.txt");
    assert!(deployed.is_file(), "the run deployed the mod");
    let journal = latest_journal(&root);
    let elsewhere = root.parent().expect("the fixture sits in a folder");
    run(
        elsewhere,
        &[
            "cleanup-run",
            &journal.display().to_string(),
            "--game",
            &root.display().to_string(),
        ],
    );

    assert!(!deployed.exists(), "the run is cleaned up from another folder");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_game_folder_moved_with_its_mods_still_runs_them()
{
    // Profiles name their mods' configs, and configs their library sources, by
    // absolute paths into the state folder as it was. Once the game folder
    // moved (Steam's "move install folder", a new drive, a rename) every one
    // named the old place: each profile's run refused ("has no readable
    // mod.json") and every imported mod's source read as missing, though all
    // of it had moved along inside the game folder.
    let root = temp_root("moved-game");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("moving-mod.zip");
    write_zip(&package, &[("CLEO/moving.cs", b"script")]);
    run(&root, &["import", &package.display().to_string(), "--game", &game]);
    let config = root
        .join(".sa-mod-manager")
        .join("mods")
        .join("moving-mod")
        .join("mod.json");
    run(&root, &["profile-add", "moving", &config.display().to_string(), "--game", &game]);

    let moved = root.with_file_name(format!(
        "{}-moved",
        root.file_name().and_then(|name| name.to_str()).expect("fixture name")
    ));
    fs::rename(&root, &moved).expect("move the game folder");
    let game = moved.display().to_string();
    run(&moved, &["prepare-run", "moving", "--game", &game]);

    let deployed = moved.join("CLEO").join("moving.cs");
    assert_eq!(fs::read(&deployed).expect("the mod is deployed in the moved game"), b"script");
    let journal = latest_journal(&moved);
    run(&moved, &["cleanup-run", &journal.display().to_string(), "--game", &game]);
    assert!(!deployed.exists(), "the run is cleaned up");
    fs::remove_dir_all(&moved).expect("remove fixture");
}

#[test]
fn a_mistyped_game_folder_is_refused_not_created()
{
    // `--game` named a folder that does not exist (a typo). The command made
    // it, with a state folder and the profile inside, and reported success,
    // so the profile never showed up in the real game.
    let root = temp_root("missing_game");
    let typo = root.join("Grand Theft Auto San Andres");

    let refused = run_expect_failure(&root, &["profile-new", "racing", "--game", &typo.display().to_string()]);

    assert!(!typo.exists(), "nothing is created for a folder that does not exist");
    let message = String::from_utf8_lossy(&refused.stderr);
    assert!(message.contains("not found"), "{message}");
    fs::remove_dir_all(&root).expect("remove fixture");
}
