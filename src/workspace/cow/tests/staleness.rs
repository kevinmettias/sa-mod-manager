//! Tests of when an environment reads as stale: game version or generation changes and every edit a run honours.

use crate::prelude::FixtureValue;
use super::*;

pub(super) fn write_version_record(root: &Path, variant: &str, display: &str)
{
    let path = state_directory(root).join("game").join("version.json");
    fs::create_dir_all(path.parent().fixture("version parent")).fixture("game dir");
    fs::write(
        &path,
        format!(
            r#"{{"version":1,"adapter":"gta-sa","variant":"{variant}","display":"{display}","detected_unix":1,"generation":1,"evidence":[]}}"#
        ),
    )
    .fixture("write version record");
}

#[test]
fn a_game_update_the_version_label_does_not_show_marks_the_environment_stale()
{
    // A patch to an install outside Steam changes the exe but not the
    // display label, and has no build id. The manager counts it as a game
    // update (a new generation), but the environment's version key did
    // not change, so it kept running its copy of the old game.
    let root = fixture();
    let path = state_directory(&root).join("game").join("version.json");
    fs::create_dir_all(path.parent().fixture("version parent")).fixture("game dir");
    let record = |fingerprint: &str, generation: u64| {
        return format!(
            r#"{{"version":1,"adapter":"gta-sa","variant":"sa-1.0","display":"1.0 US","detected_unix":1,"generation":{generation},"exe_fingerprint":"{fingerprint}","evidence":[]}}"#
        );
    };
    let record_value_2 = record("gta_sa.exe:1:1", 1);
    fs::write(&path, record_value_2).fixture("write version record");
    build_environment(&root, "p").fixture("build");
    assert!(!environment_status(&root, "p").fixture("status").stale);

    let record_value = record("gta_sa.exe:2:2", SAMPLE_RECORD_SECS);
    fs::write(&path, record_value).fixture("record the update");

    let status = environment_status(&root, "p").fixture("status after update");
    assert!(status.game_version_changed, "the game was updated");
    assert!(status.stale);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_game_version_change_marks_the_environment_stale()
{
    let root = fixture();
    write_version_record(&root, "sa-1.0-us", "1.0 US");
    let report = build_environment(&root, "p").fixture("build");
    let manifest = read_manifest(&root, "p")
        .fixture("read manifest")
        .fixture("manifest");
    // The build's preflight detects the game it copies and records it, as
    // a run's does; the manifest names that game.
    assert!(manifest.game_version.is_some(), "the build records the game version");
    assert_eq!(manifest.game_version, current_game_version(&root));
    let status = environment_status(&root, "p").fixture("status");
    assert!(!status.stale);
    assert!(!status.game_version_changed);

    write_version_record(&root, "sa-1.01-eu", "1.01 EU");
    let status = environment_status(&root, "p").fixture("status after update");
    assert!(status.game_version_changed);
    assert!(
        status.stale,
        "a game update invalidates the environment even with the same profile"
    );
    assert_eq!(report.profile, "p");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn every_edit_a_run_honours_marks_the_environment_stale()
{
    // Staleness compared only enabled ids, order, config paths and tree
    // hashes. A skip, a winner, a mod's own config or the ModLoader
    // priorities changed what a run deploys while the environment still
    // read as current, so Play launched the old files.
    let edits = stale_edit_cases();
    for (edit, apply) in edits
    {
        let root = fixture();
        build_environment(&root, "p").fixture("build");
        assert!(!environment_status(&root, "p").fixture("status").stale, "{edit}: fresh build");
        apply(&root);
        assert!(environment_status(&root, "p").fixture("status").stale, "{edit}: marks it stale");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}

/// One profile edit per run-honoured input, each applied to a built environment.
// the fixtures are heterogeneous closures, so the call is deliberately an
// indirect one through a boxed trait object
pub(super) type PathEdit<'a> = (&'a str, Box<dyn Fn(&Path)>);

/// Every edit a run honours, paired with how to apply it.
pub(super) fn stale_edit_cases() -> Vec<PathEdit<'static>>
{
return vec![
    (
        "skip a file",
        Box::new(|root: &Path| {
            crate::workspace::set_profile_skip_file(root, "p", "mod.dat", ProfileModActivation::Enabled).fixture("skip");
        }),
    ),
    (
        "choose a winner",
        Box::new(|root: &Path| {
            crate::workspace::set_profile_winner(root, "p", "data/mod.dat", Some("m")).fixture("winner");
        }),
    ),
    (
        "turn the mod's config off",
        Box::new(|root: &Path| {
            let path = state_directory(root).join("mods").join("m").join("mod.json");
            let text = fs::read_to_string(&path).fixture("read config");
            fs::write(&path, text.replace(r#""enabled":true,"install_roots""#, r#""enabled":false,"install_roots""#))
                .fixture("write config");
        }),
    ),
    (
        "set a ModLoader priority",
        Box::new(|root: &Path| {
            crate::workspace::write_modloader_overrides(
                &state_directory(root),
                "p",
                &BTreeMap::from([("m".to_string(), 0)]),
            )
            .fixture("write overrides");
        }),
    ),
];
}

#[test]
fn status_detects_a_profile_changed_since_the_build()
{
    let root = fixture();
    build_environment(&root, "p").fixture("build");
    assert!(!environment_status(&root, "p").fixture("status").stale);
    let path = state_directory(&root).join("profiles").join("p.json");
    let mut profile = read_profile_json(&path).fixture("read profile");
    profile.mods.first_mut().fixture("the profile's mod").load_order = SAMPLE_SECOND_LOAD_ORDER;
    write_profile_json(&root, &profile).fixture("write profile");
    let status = environment_status(&root, "p").fixture("status");
    assert!(status.stale);
    let error = launch_environment(&root, "p", LaunchWait::Detach).expect_err("stale launch");
    assert!(format!("{error}").contains("stale"));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_launch_setting_does_not_make_the_environment_stale()
{
    // Staleness hashed the profile file whole, so a setting only a launch
    // reads made a built environment stale: the save vault the first
    // environment launch binds to the profile was written, and that
    // launch then refused its own environment ("the profile changed since
    // it was built"). Launch arguments, the display title and the online
    // policy did the same. What a deployment reads still does.
    let root = fixture();
    build_environment(&root, "p").fixture("build");
    let path = state_directory(&root).join("profiles").join("p.json");
    let mut profile = read_profile_json(&path).fixture("read profile");
    profile.launch_args = vec!["-windowed".to_string()];
    profile.extra.insert("save_set".to_string(), serde_json::json!("vault-p"));
    profile.extra.insert("display_name".to_string(), serde_json::json!("Racing"));
    profile.extra.insert("online_policy".to_string(), serde_json::json!("single-player"));
    write_profile_json(&root, &profile).fixture("write launch settings");
    assert!(!environment_status(&root, "p").fixture("status").stale, "launch settings deploy nothing");

    profile.extra.insert("skip_files".to_string(), serde_json::json!(["mod.dat"]));
    write_profile_json(&root, &profile).fixture("skip a file");
    assert!(environment_status(&root, "p").fixture("status").stale, "a skipped file changes what deploys");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn an_edit_to_a_mod_used_in_place_makes_its_environment_stale()
{
    // A dev link or an adopted folder is used where it lies, not copied
    // into the library, so no import record changes when it is edited.
    // The inputs revision hashed only the import record, and an edited
    // dev folder left the environment current: a launch ran the code the
    // environment was built with, though a dev link promises the next run
    // picks up its edits.
    let root = fixture();
    let work = root.join("devwork").join("m");
    fs::create_dir_all(work.join("payload")).fixture("create work folder");
    fs::write(work.join("payload").join("mod.dat"), b"modded").fixture("write work file");
    let config_path = state_directory(&root).join("mods").join("m").join("mod.json");
    let config = serde_json::json!({
        "version": 1, "id": "m", "package": work.display().to_string(), "source_root": work.display().to_string(), "enabled": true,
        "install_roots": [{"source": "payload", "target": "data", "kind": "modloader", "enabled": true, "optional": false}]
    });
    fs::write(&config_path, config.to_string()).fixture("point the mod at its work folder");
    build_environment(&root, "p").fixture("build");
    assert!(!environment_status(&root, "p").fixture("status").stale, "just built");

    fs::write(work.join("payload").join("mod.dat"), b"modded again, longer").fixture("edit the work file");

    assert!(environment_status(&root, "p").fixture("status").stale, "the edit is not in the environment");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn rewording_a_game_version_label_leaves_the_environment_current()
{
    // The version key held the adapter package's display name. Rewording it
    // (the game unchanged: same adapter, variant, version and build) marked
    // every environment of the game stale, and a launch rebuilt it: a whole
    // copy of the game, minutes long from Steam with nothing on screen.
    let root = fixture();
    build_environment(&root, "p").fixture("build");
    // The build detected and recorded the game; reword only its label.
    let path = state_directory(&root).join("game").join("version.json");
    let mut record: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).fixture("read the record")).fixture("parse the record");
    let label = record.get_mut("display").fixture("a label");
    let display = label.as_str().fixture("the label is text").to_string();
    *label = serde_json::Value::String(format!("{display}: reworded"));
    fs::write(&path, record.to_string()).fixture("reword the label");

    let status = environment_status(&root, "p").fixture("status after the rewording");
    assert!(!status.game_version_changed, "the same game");
    assert!(!status.stale);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_version_identity_keeps_what_names_the_game_and_drops_the_label()
{
    assert_eq!(
        version_identity("gta-iv:iv-ce:GTA IV: Complete Edition:b14009960"),
        "gta-iv:iv-ce:b14009960"
    );
    assert_eq!(version_identity("gta-sa:sa-1.0-us:1.0 US:v1.0:b459558"), "gta-sa:sa-1.0-us:v1.0:b459558");
    assert_eq!(version_identity("gta-sa:sa-1.0-us:1.0 US"), "gta-sa:sa-1.0-us");
    assert_ne!(
        version_identity("gta-iv:iv-ce:Complete Edition:b1"),
        version_identity("gta-iv:iv-ce:Complete Edition:b2"),
        "a Steam update is still a change"
    );
}
