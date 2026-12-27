//! Tests of names that an older program found being read again by the window.

use crate::prelude::FixtureValue;
use crate::prelude::*;
use crate::window::ManagerWindow;
use super::*;

/// Longer than reading one readme takes on a busy computer.
const PATIENCE: Duration = Duration::from_secs(30);

fn wait_for_the_task(ui: &mut ManagerWindow)
{
    let begun = Instant::now();
    while ui.task.is_some() && begun.elapsed() < PATIENCE
    {
        ui.poll_task();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(ui.task.is_none(), "the names are read");
}

#[test]
fn names_that_an_older_program_found_are_read_again_once()
{
    let root = test_root("ui_renewed_names");
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).fixture("game");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("exe");
    let package = root.join("Wheel Detach");
    let payload = package.join("modloader").join("wheel").join("a.dff");
    fs::create_dir_all(payload.parent().fixture("payload dir")).fixture("payload dir");
    fs::write(&payload, b"one").fixture("payload");
    fs::write(package.join("readme.txt"), "Instructions:\n\nBy default, the wheel comes off with difficulty.\n").fixture("readme");
    let options = CommandOptions {
        game_root: game_root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    crate::workspace::import_package_with_options(
        &package,
        &options,
        crate::workspace::OptionSelection::DeclaredOnly,
        crate::workspace::RootRefresh::Keep,
    )
    .fixture("import");
    let mod_id = package_id(&package);
    let names = state_directory(&game_root).join("display_meta.json");
    let old = serde_json::json!({
        "version": 1,
        "mods": { &mod_id: { "title": "By default, the wheel comes off with difficulty.", "source_kind": "readme" } },
    });
    fs::write(&names, old.to_string()).fixture("the names of an older program");

    let mut ui = ManagerWindow::new(game_root, test_preferences());
    let ctx = eframe::egui::Context::default();
    ui.renew_outdated_names(&ctx);
    assert!(ui.task.is_some(), "the names are outdated");
    wait_for_the_task(&mut ui);
    let title = ui.display_records.get(&mod_id).and_then(|record| return record.title.clone());
    assert_eq!(title.as_deref(), Some("Wheel Detach"));

    ui.names_checked_for = None;
    ui.renew_outdated_names(&ctx);
    assert!(ui.task.is_none(), "nothing is left to read again");
    fs::remove_dir_all(&root).fixture("remove");
}
