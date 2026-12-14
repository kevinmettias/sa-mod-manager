//! Steam Workshop discovery in the library the game install lives in.

use std::fs;
use super::*;

/// Workshop discovery follows the install's own Steam library, not whichever
/// library happens to be registered first: the game may live on another drive.
#[test]
fn steam_workshop_reads_the_library_the_install_lives_in()
{
    let root = temp_root("workshop-library");
    let library = root.join("SteamLibrary");
    let game = library.join("steamapps").join("common").join("GTA SA");
    fs::create_dir_all(&game).expect("create game dir");
    fs::write(game.join("gta_sa.exe"), b"exe").expect("write exe");
    let workshop = library.join("steamapps").join("workshop");
    fs::create_dir_all(&workshop).expect("create workshop dir");
    fs::write(
        workshop.join("appworkshop_12120.acf"),
        "\"AppWorkshop\"\n{\n\t\"appid\"\t\t\"12120\"\n\t\"WorkshopItemsInstalled\"\n\t{\n\t\t\"123456\"\n\t\t{\n\t\t\t\"size\"\t\"42\"\n\t\t\t\"timeupdated\"\t\"1700000000\"\n\t\t\t\"manifest\"\t\"7\"\n\t\t}\n\t}\n}\n",
    )
    .expect("write workshop manifest");
    let game_text = game.display().to_string();
    let output = run(
        &root,
        &["steam", "workshop", "12120", "--install", &game_text],
    );
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("1 item(s)"), "{text}");
    assert!(text.contains("42 byte(s)"), "{text}");
    assert!(text.contains(library.to_str().expect("library path")), "{text}");
    fs::remove_dir_all(&root).expect("remove fixture");
}
