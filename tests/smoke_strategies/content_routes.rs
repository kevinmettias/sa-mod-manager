//! A game nobody has heard of says in its package alone where the kinds of content that many games share go.

use std::fs;
use std::path::Path;
use super::harness::{run_with_env, temp_root, write_zip};

const PLACEMENT: &str = "[destinations]\n\"direct-managed\" = \"mods/{package}\"\nburrow = \"wombat/burrow\"\n";

/// Where the archive's one script goes in a game whose `placement.toml` is `placement`.
fn previewed(name: &str, placement: &str) -> String
{
    let root = temp_root(name);
    let game = root.join("WombatGame");
    fs::create_dir_all(&game).expect("create game folder");
    fs::write(game.join("Wombat.exe"), b"exe").expect("write game executable");
    let package = root.join("packages").join("wombat");
    fs::create_dir_all(&package).expect("create package folder");
    for (file, text) in [
        (
            "package.toml",
            "id = \"wombat\"\nversion = \"0.1.0\"\ncontract = \"1.0-draft\"\nadapter = \"wombat\"\ncapabilities = [\"game\", \"discovery\", \"placement\", \"variants\"]\ndepends = [\"component-recognition >= 0.1.0\"]\n",
        ),
        ("game.toml", "[game]\nname = \"Wombat\"\n"),
        ("discovery.toml", "[discovery]\nexecutables = [\"Wombat.exe\"]\n"),
        ("variants.toml", "[[variant]]\nid = \"wombat\"\ndisplay_name = \"Wombat\"\nexecutables = [\"Wombat.exe\"]\n"),
        ("placement.toml", placement),
    ]
    {
        fs::write(package.join(file), text).expect("write a package file");
    }
    let payload = root.join("digging.zip");
    write_zip(&payload, &[("digging.cs", b"script")]);
    let roots = std::env::join_paths([root.join("packages"), Path::new(env!("CARGO_MANIFEST_DIR")).join("packages")])
        .expect("package roots fit one variable")
        .into_string()
        .expect("the package roots are Unicode");
    let config = root.join("manager-config.json").display().to_string();
    let preview = run_with_env(
        &root,
        &["dry-install", &payload.display().to_string(), "--game", &game.display().to_string()],
        &[("SA_MOD_MANAGER_PACKAGE_ROOTS", roots.as_str()), ("SA_MOD_MANAGER_CONFIG", config.as_str())],
    );
    let text = String::from_utf8_lossy(&preview.stdout).replace('\\', "/");
    fs::remove_dir_all(&root).expect("remove fixture");
    return text;
}

#[test]
fn a_new_game_sends_a_shared_kind_of_content_to_its_own_folder()
{
    let text = previewed("content-routes", &format!("{PLACEMENT}\n[routes]\nscript = \"burrow\"\n"));
    assert!(text.lines().any(|line| return line.contains("digging.cs -> ") && line.trim_end().ends_with("WombatGame/wombat/burrow")), "the package's route decides: {text}");
}

#[test]
fn a_game_that_says_nothing_about_a_kind_of_content_gets_no_folder_of_another_game()
{
    let text = previewed("content-without-route", PLACEMENT);
    assert!(text.contains("digging.cs"), "{text}");
    for elsewhere in ["CLEO", "modloader", "burrow"]
    {
        assert!(!text.contains(elsewhere), "the game never named `{elsewhere}`: {text}");
    }
}
