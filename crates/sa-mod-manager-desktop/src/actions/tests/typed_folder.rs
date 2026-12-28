//! Tests of opening another game by typing its folder.

use crate::prelude::FixtureValue;
use crate::window::{ManagerWindow, TypedFolder};
use super::*;

fn type_and_open(ui: &mut ManagerWindow, text: &str) -> bool
{
    ui.inputs.typed_folder = TypedFolder { text: Some(text.to_string()), refused: None };
    return ui.open_typed_folder();
}

#[test]
fn a_typed_folder_is_opened_only_when_there_is_one()
{
    let game_root = test_root("ui_typed_folder");
    crate::workspace::ensure_state(&game_root).fixture("create state");
    let mut ui = ManagerWindow::new(game_root.clone(), test_preferences());
    let missing = game_root.join("no-game-here");

    assert!(!type_and_open(&mut ui, "12.5"), "no whole path");
    assert!(!type_and_open(&mut ui, "  "));
    assert!(!type_and_open(&mut ui, &missing.display().to_string()));
    let refused = ui.inputs.typed_folder.refused.clone().fixture("the reason");
    assert!(refused.contains("no-game-here"), "{refused}");
    assert_eq!(ui.game_root(), game_root);
    assert!(!missing.exists());

    // A folder without a game is shown as one, and nothing is written into it.
    fs::create_dir_all(&missing).fixture("create a folder");
    ui.inputs.variant = "of the first game".to_string();
    assert!(type_and_open(&mut ui, &format!("\"{}\"", missing.display())), "in quotes, as the Explorer copies it");
    assert_eq!(ui.game_root(), missing);
    assert!(ui.inputs.variant.is_empty() && ui.inputs.typed_folder.text.is_none());
    assert_eq!(fs::read_dir(&missing).fixture("list the folder").count(), 0);
    fs::remove_dir_all(&game_root).fixture("remove fixture");
}
