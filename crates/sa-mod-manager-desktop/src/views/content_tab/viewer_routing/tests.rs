//! Tests that the Content tab shows a game's files as that game's package
//! describes them: the package is loaded beside the shipped ones, two mods are
//! installed, the profile is scanned and the tab is painted.

use crate::prelude::*;
use crate::test_support::{AddedPackages, StubGame, remove_fixture_tree, test_fixture_root};
use crate::preferences::UiPreferences;
use crate::window::ManagerWindow;
use eframe::egui;

const CATEGORIES: &str = r#"
[[viewer]]
id = "hook-table"
group_by = "folder"
badges = ["conflicts"]

[[viewer.section]]
title = "hooks"
note = "Loaded in name order."
match_extensions = ["hook"]
companion_extensions = ["ini"]
columns = [{ show = "target", label = "Hook file" }, "winner", "companions"]

[[viewer.section]]
title = "left over"

[[category]]
id = "hooks"
label = "Hooks"
viewer = "hook-table"
match_extensions = ["hook"]
match_folders = ["hooks"]
"#;

const RUNTIME: &str = r#"
[[runtime]]
name = "Crate Loader"
asi = "crates.dll"
folder = "crates"
kind = "crate-loader"
capabilities = ["folder-priorities"]
config_file = "crates.ini"
"#;

/// A game whose package declares its own viewer and loader, and one whose
/// package declares neither.
fn write_games(fixture: &Path) -> AddedPackages
{
    let declared: &[(&str, &str)] = &[("content-categories", CATEGORIES), ("infrastructure", RUNTIME)];
    for (id, capabilities) in [("hook-game", declared), ("plain-game", &[])]
    {
        let game = StubGame {
            id,
            operations: &["propose_operations"],
            needle: "",
            accepted: "{}",
            refused: "{}",
            capabilities,
        };
        game.write(&fixture.join("packages"));
        game.install(&fixture.join(id));
    }
    return AddedPackages::load(&fixture.join("packages"));
}

/// Install a mod with `files`, and put it at the end of the profile.
fn install_mod(game_root: &Path, id: &str, files: &[&str])
{
    let state = state_directory(game_root);
    let source = state.join("library").join(id).join("source");
    for file in files
    {
        let path = source.join(file);
        fs::create_dir_all(path.parent().fixture("a containing folder")).fixture("create the mod");
        fs::write(&path, id).fixture("write the mod");
    }
    let config = state.join("mods").join(id).join("mod.json");
    fs::create_dir_all(config.parent().fixture("config folder")).fixture("create the config folder");
    let document = serde_json::json!({
        "version": 1, "id": id, "package": id, "enabled": true, "source_root": source,
        "install_roots": [{"source": ".", "target": ".", "kind": "direct", "enabled": true, "optional": false}],
    });
    fs::write(&config, document.to_string()).fixture("write the config");
    crate::workspace::add_mod_to_profile_json(game_root, "default", &config).fixture("add to the profile");
}

/// The UI of a game with both mods installed and its content scanned.
fn scanned(game_root: PathBuf) -> ManagerWindow
{
    install_mod(&game_root, "early", &["hooks/speed.hook", "crates/pack/wheel.bin"]);
    install_mod(
        &game_root,
        "late",
        &["hooks/speed.hook", "hooks/speed.ini", "hooks/readme.txt", "other/turn.hook"],
    );
    let mut ui = ManagerWindow::new(game_root, UiPreferences::default());
    ui.scan_content_now();
    assert!(ui.content.index.is_some(), "the profile is scanned: {:?}", ui.content.failure);
    return ui;
}

/// Every text the Content tab paints with the category `label` selected.
fn painted(ui: &mut ManagerWindow, label: &str) -> Vec<String>
{
    ui.content.category = ui.content_categories().all().find(|category| return category.label() == label);
    assert!(ui.content.category.is_some(), "the game has a category {label}");
    let ctx = egui::Context::default();
    let mut texts = Vec::new();
    // A grid learns its column widths in the first frame and shows in the next.
    for _ in 0..2
    {
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |panel| return ui.content_panel(panel));
        });
        texts.clear();
        for clipped in &output.shapes
        {
            collect_texts(&clipped.shape, &mut texts);
        }
    }
    return texts;
}

fn collect_texts(shape: &egui::Shape, texts: &mut Vec<String>)
{
    match shape
    {
        egui::Shape::Text(text) => texts.push(text.galley.text().to_string()),
        egui::Shape::Vec(shapes) =>
        {
            for inner in shapes
            {
                collect_texts(inner, texts);
            }
        }
        _ => {}
    }
}

#[test]
fn a_package_declared_viewer_is_shown_without_a_host_change()
{
    let fixture = test_fixture_root("viewer_routing");
    let packages = write_games(&fixture);
    let mut ui = scanned(fixture.join("hook-game"));

    let texts = painted(&mut ui, "Hooks");

    let shown = |text: &str| return texts.iter().any(|painted| return painted == text);
    assert!(texts.windows(2).any(|pair| return *pair == ["Hooks", "4"]), "every file of the category is counted: {texts:?}");
    assert!(shown("hooks — 3 files, 1 conflicts"), "one group per folder: {texts:?}");
    assert!(shown("other — 1 files"), "{texts:?}");
    assert!(shown("1 hooks") && shown("Loaded in name order."), "the section and its note: {texts:?}");
    assert!(shown("Hook file") && shown("Companions"), "the columns the package names: {texts:?}");
    assert!(shown("speed.ini"), "the companion shares its hook's row: {texts:?}");
    assert!(!shown("hooks/speed.ini"), "and has no row of its own: {texts:?}");
    assert!(shown("1 left over") && shown("hooks/readme.txt"), "{texts:?}");
    drop(packages);
    remove_fixture_tree(&fixture);
}

#[test]
fn files_in_the_declared_loader_folder_are_grouped_by_mod_folder()
{
    let fixture = test_fixture_root("viewer_loader_folder");
    let packages = write_games(&fixture);
    let mut ui = scanned(fixture.join("hook-game"));

    let texts = painted(&mut ui, "Crate Loader");

    assert!(
        texts.iter().any(|text| return text.starts_with("pack — priority") && text.ends_with("1 files")),
        "one group per folder the loader reads: {texts:?}"
    );
    drop(packages);
    remove_fixture_tree(&fixture);
}

#[test]
fn a_games_viewer_and_loader_do_not_apply_to_another_game()
{
    let fixture = test_fixture_root("viewer_other_game");
    let packages = write_games(&fixture);
    let ui = scanned(fixture.join("plain-game"));

    let index = ui.content.index.as_ref().fixture("the scan builds an index");
    let labels: BTreeSet<String> = index.categories.all().map(|category| return category.label()).collect();
    assert!(!labels.contains("Hooks") && !labels.contains("Crate Loader"), "{labels:?}");
    let used: BTreeSet<String> = index.entries.iter().map(|entry| return entry.category.label()).collect();
    let shared = |id: &str| return ContentCategory::from_str(id).fixture("a shipped shared category").label();
    assert_eq!(used, BTreeSet::from(["settings", "notes", "other"].map(shared)), "its files go by the shared categories alone");
    drop(packages);
    remove_fixture_tree(&fixture);
}
