use super::*;
use crate::prelude::Instant;
use crate::prelude::{FixtureValue, Path, fs};
use crate::preferences::UiPreferences;

const FIXTURE: &str = "packages/gta-sa/fixtures/progress_fixture.b";

/// A made-up install with the profiles `default` and `other`, each with its own
/// save folder below it.
fn game(name: &str) -> PathBuf
{
    let root = crate::test_support::test_fixture_root(name);
    fs::create_dir_all(&root).fixture("create the game folder");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write the executable");
    crate::workspace::ensure_state(&root).fixture("create the state folder");
    for profile in ["default", "other"]
    {
        let _ = crate::workspace::create_profile(&root, profile);
        set_save_root(&root, profile, &format!("saves-{profile}"));
    }
    return root;
}

fn set_save_root(root: &Path, profile: &str, folder: &str)
{
    fs::create_dir_all(root.join(folder)).fixture("create the save folder");
    let policy = crate::workspace::SavePolicyOverrides {
        save_root: Some(root.join(folder)),
        ..crate::workspace::SavePolicyOverrides::default()
    };
    crate::workspace::set_profile_save_policy(root, profile, &policy).fixture("set the save folder");
}

fn put_save(path: &Path)
{
    fs::copy(crate::test_support::repository_root().join(FIXTURE), path).fixture("copy the save fixture");
}

/// A window on the game whose watcher has seen everything there is now.
fn window(root: &Path) -> ManagerWindow
{
    let mut ui = ManagerWindow::new(root.to_path_buf(), UiPreferences::default());
    ui.follow_open_game();
    ui.tick_save_watcher(&egui::Context::default());
    return ui;
}

/// Whether the panels are told to read again once a write has settled. The time is for a
/// computer with much else to do.
fn is_read_again(ui: &mut ManagerWindow) -> bool
{
    let revision = ui.save_source.revision();
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(20)
    {
        ui.tick_save_watcher(&egui::Context::default());
        if ui.save_source.revision() != revision
        {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    return false;
}

#[test]
fn a_game_without_a_save_is_told_from_one_that_was_not_looked_at()
{
    let root = game("watch-no-save");
    let mut ui = window(&root);
    assert!(!ui.has_no_save(), "nobody has looked into the folder yet");
    ui.refresh_saves();
    assert!(ui.has_no_save());
    put_save(&root.join("saves-default").join("GTASAsf1.b"));
    ui.refresh_save_files();
    assert!(!ui.has_no_save());
    fs::remove_dir_all(&root).fixture("remove the game folder");
}

#[test]
fn a_save_folder_set_while_the_window_is_open_is_read_at_once()
{
    let root = game("watch-new-root");
    let mut ui = window(&root);
    assert!(ui.save_source.newest(&root).read().is_err(), "there is no save yet");
    fs::create_dir_all(root.join("elsewhere")).fixture("create the folder");
    put_save(&root.join("elsewhere").join("GTASAsf1.b"));
    set_save_root(&root, "default", "elsewhere");
    assert!(is_read_again(&mut ui), "the save was there before the watcher looked");
    let opened = ui.save_source.newest(&root).read().fixture("the new folder's save");
    assert!(opened.label.path.starts_with(root.join("elsewhere")), "{}", opened.label.path.display());
    fs::remove_dir_all(&root).fixture("remove the game folder");
}

#[test]
fn the_panels_read_the_profile_the_window_shows_and_say_when_it_is_not_the_active_one()
{
    let root = game("watch-profile");
    put_save(&root.join("saves-default").join("GTASAsf1.b"));
    put_save(&root.join("saves-other").join("GTASAsf2.b"));
    crate::workspace::set_active_profile(&root, "other").fixture("make the other profile active");
    let mut ui = window(&root);
    ui.selected_profile = "default".to_string();
    ui.follow_open_game();
    std::thread::sleep(POLL_INTERVAL);
    ui.tick_save_watcher(&egui::Context::default());
    let label = ui.save_source.newest(&root).read().fixture("the profile's save").label;
    assert_eq!(label.file_name(), "GTASAsf1.b");
    assert!(label.origin.contains("`default`") && label.origin.contains("`other`"), "{}", label.origin);

    crate::workspace::set_active_profile(&root, "default").fixture("make the shown profile active");
    assert!(is_read_again(&mut ui), "what the panels say about the save changed");
    let label = ui.save_source.newest(&root).read().fixture("the profile's save").label;
    assert_eq!(label.origin, "newest save in the game's save folder");
    fs::remove_dir_all(&root).fixture("remove the game folder");
}

#[test]
fn a_game_opens_with_its_own_active_profile()
{
    // Another game's profile of the same name used to stay selected, and the
    // map and the checklist read that profile's save.
    let first = game("watch-first-game");
    let second = game("watch-second-game");
    crate::workspace::set_active_profile(&second, "other").fixture("the second game's active profile");
    let mut ui = window(&first);
    assert_eq!(ui.selected_profile, "default");
    ui.inputs.game_root = second.display().to_string();
    ui.refresh();
    assert_eq!(ui.selected_profile, "other");
    ui.selected_profile = "default".to_string();
    ui.refresh();
    assert_eq!(ui.selected_profile, "default", "a profile picked in this game stays picked");
    for root in [first, second]
    {
        fs::remove_dir_all(&root).fixture("remove the game folder");
    }
}

#[test]
fn binding_a_save_set_reads_the_save_of_that_set()
{
    let root = game("watch-binding");
    put_save(&root.join("saves-default").join("GTASAsf1.b"));
    let live = root.join("saves-default");
    let roots = [crate::workspace::SaveRootSource { label: "saves", path: live.as_path() }];
    crate::workspace::create_save_set(&root, "main", None, crate::workspace::NewSaveSetSource::Live(&roots))
        .fixture("create the save set");
    let mut ui = window(&root);
    crate::workspace::set_profile_save_set(&root, "default", Some("main")).fixture("bind the save set");
    assert!(is_read_again(&mut ui));
    let label = ui.save_source.newest(&root).read().fixture("the set's save").label;
    assert_eq!(label.origin, "newest save of this profile");
    assert!(label.place.describe().contains("main"), "{}", label.place.describe());
    fs::remove_dir_all(&root).fixture("remove the game folder");
}

#[test]
fn a_save_picked_outside_the_save_folder_is_followed()
{
    let root = game("watch-picked");
    let elsewhere = root.join("backup");
    fs::create_dir_all(&elsewhere).fixture("create a folder that is not watched");
    let picked = elsewhere.join("GTASAsf5.b");
    put_save(&picked);
    let mut ui = window(&root);
    ui.save_source.pick(picked.clone());
    std::thread::sleep(POLL_INTERVAL);
    let revision = ui.save_source.revision();
    ui.tick_save_watcher(&egui::Context::default());
    assert_eq!(ui.save_source.revision(), revision, "picking it already had the panels read it");

    fs::write(elsewhere.join("notes.txt"), b"nothing").fixture("write another file");
    fs::write(&picked, b"the game saved over it").fixture("change the save");
    assert!(is_read_again(&mut ui));
    fs::remove_dir_all(&root).fixture("remove the game folder");
}

#[test]
fn moving_to_another_profile_reads_its_save_once()
{
    let root = game("watch-switch");
    let mut ui = window(&root);
    ui.selected_profile = "other".to_string();
    ui.follow_open_game();
    let revision = ui.save_source.revision();
    std::thread::sleep(POLL_INTERVAL);
    ui.tick_save_watcher(&egui::Context::default());
    assert_eq!(ui.save_source.revision(), revision, "the switch itself had the panels read again");
    put_save(&root.join("saves-other").join("GTASAsf1.b"));
    assert!(is_read_again(&mut ui), "and the other profile's folder is watched");
    fs::remove_dir_all(&root).fixture("remove the game folder");
}
