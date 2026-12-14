//! The `game` command describes the detected adapter's own runtime.

use std::fs;
use super::*;

/// `game` describes the detected adapter's runtime. GTA IV must not be judged
/// against the SA Mod Loader/CLEO checklist, which made a healthy install look
/// like it was missing every executable and loader.
#[test]
fn game_reports_an_iv_install_without_the_sa_checklist()
{
    let root = temp_root("game-iv");
    let game = root.join("GTAIV");
    fs::create_dir_all(game.join("plugins")).expect("create plugins");
    fs::write(game.join("GTAIV.exe"), b"exe").expect("write exe");
    fs::write(game.join("plugins").join("FusionFix.asi"), b"asi").expect("write plugin");
    let game_text = game.display().to_string();

    let output = run(&root, &["game", "--game", &game_text]);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Game executable"), "{text}");
    assert!(text.contains("GTAIV.exe"), "{text}");
    assert!(text.contains("plugins/"), "{text}");
    assert!(
        !text.contains("Mod Loader ASI") && !text.contains("cleo runtime"),
        "the SA checklist does not describe IV: {text}"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}
