//! Tests of live-folder recognition and the root drift and suggested options a preview reports.

use crate::workspace::live_package::{
    is_package_live_inside_game, root_drift, root_key, suggested_includes,
};
use super::*;

#[test]
fn a_live_package_inside_the_game_is_recognized()
{
    let root = Path::new("F:/Games/SA");
    assert!(is_package_live_inside_game(
        root,
        Path::new("F:/Games/SA/modloader/SkyGfx")
    ));
    assert!(is_package_live_inside_game(
        root,
        Path::new(r"F:\Games\SA\modloader\SkyGfx")
    ));
    assert!(!is_package_live_inside_game(
        root,
        Path::new("E:/Mods/GTa Sa/SkyGfx.7z")
    ));
    assert!(!is_package_live_inside_game(
        root,
        Path::new("F:/Games/SA2/Mod")
    ));
}

#[test]
fn a_live_folder_named_by_another_spelling_of_its_path_is_still_refused()
{
    // The guard compared path text. Run from the game folder,
    // `import modloader\MyMod` (or a path through `..`) named the adopted
    // folder differently, passed, and copied it into the library as a
    // second mod deploying over the same folder.
    let stamp = format!("{}-{}", std::process::id(), unix_now());
    let relative_root = PathBuf::from("target").join(format!("live-guard-{stamp}"));
    let game_root = std::path::absolute(&relative_root).expect("absolute game root");
    let live = game_root.join("modloader").join("MyMod");
    fs::create_dir_all(&live).expect("create live folder");
    fs::write(live.join("a.dff"), b"x").expect("write live folder");
    let config_dir = state_directory(&game_root).join("mods").join("local_mymod");
    fs::create_dir_all(&config_dir).expect("create config dir");
    fs::write(
        config_dir.join("mod.json"),
        serde_json::json!({"version": 1, "id": "local_mymod", "package": live, "source_root": live})
            .to_string(),
    )
    .expect("write config");

    for package in live_package_spellings(&game_root, &relative_root)
    {
        assert!(
            crate::workspace::live_package::refuse_live_reimport(&game_root, &package, "mymod")
                .is_err(),
            "{} is the adopted folder",
            package.display()
        );
    }
    fs::remove_dir_all(&game_root).expect("remove fixture");
}

/// Every spelling of the adopted folder: relative, and through `..`.
pub(super) fn live_package_spellings(game_root: &Path, relative_root: &Path) -> Vec<PathBuf>
{
    return vec![
        relative_root.join("modloader").join("MyMod"),
        game_root.join("modloader").join("Other").join("..").join("MyMod"),
    ];
}

#[test]
fn a_removed_stored_root_suggests_the_option_that_keeps_it()
{
    let options = vec![
        "EN".to_string(),
        "EN/(settings)".to_string(),
        "PT".to_string(),
    ];
    let removed = vec![(
        "en/pedskills".to_string(),
        "modloader/pedskills".to_string(),
    )];
    assert_eq!(
        suggested_includes(&options, &removed),
        BTreeSet::from(["EN".to_string()]),
        "the shallow option is enough for a child root"
    );
    let deep = vec![(
        "en/(settings)/(hard, mod default)".to_string(),
        "x".to_string(),
    )];
    assert_eq!(
        suggested_includes(&options, &deep),
        BTreeSet::from(["EN/(settings)".to_string()]),
        "the deepest selecting option is the smallest selection"
    );
    let plan_change = vec![(
        ".".to_string(),
        "modloader/water fix".to_string(),
    )];
    assert!(
        suggested_includes(&options, &plan_change).is_empty(),
        "a root outside every option is a plan change, not a missing selection"
    );
}

#[test]
fn root_drift_reports_added_removed_and_changed_sources()
{
    let stored = vec![
        ("models".to_string(), "data".to_string()),
        ("old".to_string(), "modloader".to_string()),
    ];
    let planned = vec![
        ("models".to_string(), "models".to_string()),
        ("new".to_string(), ".".to_string()),
    ];
    let drift = root_drift(&stored, &planned);
    assert!(!drift.is_empty());
    assert_eq!(
        drift.changed,
        vec![("models".to_string(), "data".to_string(), "models".to_string())]
    );
    assert_eq!(drift.removed, vec![("old".to_string(), "modloader".to_string())]);
    assert_eq!(drift.added, vec![("new".to_string(), ".".to_string())]);
}

#[test]
fn identical_roots_have_no_drift()
{
    let roots = vec![("models".to_string(), "models".to_string())];
    assert!(root_drift(&roots, &roots).is_empty());
    assert_eq!(root_key(""), ".");
    assert_eq!(root_key("ModLoader\\"), "modloader");
}
