//! Tests of a run's profile line patches.

use crate::prelude::FixtureValue;
use super::super::{prepare_run, PrepareRunOptions};
use crate::prelude::*;
use super::*;

#[test]
fn a_profile_patch_never_edits_the_managers_own_state()
{
    // A profile's patches name a target path and apply on every run, and
    // a shared profile bundle carries them. A target inside the manager's
    // `.sa-mod-manager` folder rewrote its own records: the active
    // profile here, or a mod config's source folder or install targets.
    let game_root = test_root("patch_manager_state");
    let source = game_root.join("sources").join("m");
    fs::create_dir_all(source.join("payload")).fixture("create fixture");
    fs::write(source.join("payload").join("m.txt"), b"m").fixture("write fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write exe");
    ensure_state(&game_root).fixture("create state");
    let config = game_root.join(".sa-mod-manager").join("mods").join("m").join("mod.json");
    write_test_mod_config(
        &config,
        "m",
        &source,
        TestModConfigRoot {
            source: "payload",
            target: "modloader/m",
        },
    );
    write_profile_entries(
        &game_root,
        &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
    );
    let marker = game_root.join(".sa-mod-manager").join("active-profile");
    fs::write(&marker, "default\n").fixture("select the profile");
    let mut profile = crate::workspace::load_profile_for_edit(&game_root, "default").fixture("profile");
    profile.extra.insert(
        "patches".to_string(),
        serde_json::json!({
            ".SA-Mod-Manager/active-profile": [{"op": "replace-line", "match": "default", "line": "evil"}]
        }),
    );
    crate::workspace::write_profile_json(&game_root, &profile).fixture("save the patch");

    let report = prepare_run(&game_root, "default", PrepareRunOptions::default()).fixture("run");

    assert_eq!(fs::read_to_string(&marker).fixture("read the marker"), "default\n", "the manager's state is untouched");
    let journal = fs::read_to_string(&report.journal).fixture("read the journal");
    assert!(journal.contains("blocked_state="), "the refused patch is recorded: {journal}");
    rollback_journal(Path::new(&report.journal), &game_root).fixture("clean up");
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}
