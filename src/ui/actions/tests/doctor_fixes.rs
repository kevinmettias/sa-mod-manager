//! Tests of the doctor's safe fixes waiting for a live run.

use crate::prelude::FixtureValue;
use crate::prelude::*;
use crate::ui::san_andreas_mod_ui::SanAndreasModUi;
use super::*;

#[test]
fn the_safe_fixes_wait_for_a_live_run_even_with_nothing_to_prune()
{
    // `doctor --fix` takes the run lock before it reads modloader.ini and
    // holds it through the catalog fixes, which edit the active profile.
    // The UI's copy took the lock only around the ini write, so with
    // nothing to prune it read the ini and changed the profile under a
    // live run.
    let game_root = test_root("ui_safe_fixes_live_run");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write exe");
    fs::create_dir_all(game_root.join("modloader")).fixture("create modloader");
    fs::write(
        game_root.join("modloader").join("modloader.ini"),
        "[Folder.Config]\nProfile = Default\n",
    )
    .fixture("write ini");
    let profile = ProfileJson {
        name: "default".to_string(),
        ..Default::default()
    };
    write_profile_json(&game_root, &profile).fixture("write profile");
    let live_run = crate::planning::acquire_run_lock(&game_root).fixture("a live run holds the lock");

    let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());
    ui.apply_doctor_fixes();

    assert!(ui.last_error.is_some(), "the fixes wait for the live run: {}", ui.status);
    drop(live_run);
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}
