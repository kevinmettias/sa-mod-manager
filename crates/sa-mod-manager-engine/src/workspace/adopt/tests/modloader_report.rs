//! The read-only adopt report over `modloader/` folders: matched by manager target, never copied.

use super::*;

#[test]
fn adopts_modloader_folders_without_copying()
{
    let game_root = env::temp_dir().join(format!(
        "sa-mod-manager-adopt-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&game_root).fixture("the test fixture is created before this assertion reads it");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("the test fixture is created before this assertion reads it");
    fs::create_dir_all(game_root.join("modloader").join("KnownMod"))
        .fixture("the test fixture is created before this assertion reads it");
    fs::create_dir_all(game_root.join("modloader").join("UnknownMod"))
        .fixture("the test fixture is created before this assertion reads it");
    fs::write(game_root.join("modloader").join("KnownMod").join("a.dff"), b"a")
        .fixture("the test fixture is created before this assertion reads it");
    fs::write(game_root.join("modloader").join("UnknownMod").join("b.dff"), b"b")
        .fixture("the test fixture is created before this assertion reads it");
    fs::create_dir_all(game_root.join(".sa-mod-manager").join("mods").join("known"))
        .fixture("the test fixture is created before this assertion reads it");
    fs::write(
        game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("known")
            .join("mod.json"),
        r#"{"id":"known","package":"known","install_roots":[{"source":".","target":"modloader/KnownMod","kind":"modloader"}]}"#,
    )
    .fixture("the test fixture is created before this assertion reads it");

    let report = collect_adopt_report(&game_root).fixture("adopt the fixture");
    let known = report
        .candidates
        .iter()
        .find(|candidate| candidate.folder == "KnownMod")
        .fixture("KnownMod is listed");
    assert_eq!(known.matched_mod.as_deref(), Some("known"));
    assert!(known.confidence > CONFIDENCE_EXACT_ID);
    let unknown = report
        .candidates
        .iter()
        .find(|candidate| candidate.folder == "UnknownMod")
        .fixture("UnknownMod is listed");
    assert!(unknown.matched_mod.is_none());
    assert!(!game_root.join("library").exists(), "adopt must not copy");
    fs::remove_dir_all(&game_root).fixture("remove the test fixture");
}
