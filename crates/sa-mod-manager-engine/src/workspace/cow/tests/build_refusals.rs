//! Tests of the builds that are refused: a second build, a modded game folder and a profile a run would refuse.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn building_twice_is_refused_without_touching_the_first()
{
    let root = fixture();
    build_environment(&root, "p").fixture("build");
    let error = build_environment(&root, "p").expect_err("second build");
    assert!(format!("{error}").contains("already exists"));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn no_environment_is_built_for_a_folder_no_package_knows()
{
    let root = fixture();
    for entry in fs::read_dir(&root).fixture("list the game folder")
    {
        let path = entry.fixture("read an entry").path();
        if path.extension().is_some_and(|extension| return extension.eq_ignore_ascii_case("exe"))
        {
            fs::remove_file(&path).fixture("remove the executable");
        }
    }
    for force in [ForceMode::Unforced, ForceMode::Forced]
    {
        let options = CowBuildOptions { force, ..CowBuildOptions::default() };
        let refused = build_environment_with_options(&root, "p", options).expect_err("an unknown game");
        assert!(refused.to_string().contains("supported game install"), "{refused}");
        assert!(!environment_status(&root, "p").fixture("status").built);
    }
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn no_environment_is_built_from_a_game_folder_a_run_has_modded()
{
    // An environment copies the game folder as its vanilla base. A run
    // not cleaned up yet has its mod files there, so the environment
    // carried another run's mods it was never configured with, and kept
    // them after that run's cleanup restored the game folder.
    let root = fixture();
    let journals = state_directory(&root).join("journals");
    fs::create_dir_all(&journals).fixture("create journals");
    let apply_run = |name: &str| {
        let journal = journals.join(name);
        fs::write(&journal, "version=1\nmode=ephemeral-run\n").fixture("write journal");
        crate::planning::record_deploy_event(&root, crate::model::DeployEventKind::Prepared, "other", &journal).fixture("record prepare");
        return journal;
    };
    let clean_up = |journal: &Path| {
        crate::planning::record_deploy_event(&root, crate::model::DeployEventKind::RolledBack, "", journal).fixture("record cleanup");
    };

    let first = apply_run("run-other-1.journal");
    let built = build_environment(&root, "p");
    assert!(built.is_err(), "no build over an applied run");
    assert!(!environment_status(&root, "p").fixture("status").built);
    clean_up(&first);
    build_environment(&root, "p").fixture("build once the run is cleaned up");

    let second = apply_run("run-other-2.journal");
    let rebuilt = rebuild_environment(&root, "p");
    assert!(rebuilt.is_err(), "no rebuild over an applied run");
    assert!(
        environment_status(&root, "p").fixture("status").built,
        "the refused rebuild leaves the existing environment in place"
    );
    clean_up(&second);
    rebuild_environment(&root, "p").fixture("rebuild once the run is cleaned up");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// The fixture mod's library at import: `payload/mod.dat` and
/// `payload/new.dat`, nine bytes.
pub(super) const IMPORTED_FILES: usize = 2;

pub(super) const IMPORTED_BYTES: u64 = 9;

#[test]
fn an_environment_is_not_built_from_a_profile_a_run_would_refuse()
{
    // A native run refuses a profile whose mod library lost files since
    // the import ("library drifted"), as it refuses every preflight
    // blocker. An environment build ran no preflight: it copied what was
    // left, the mod went half-installed into an environment that called
    // itself current, and the launch went ahead.
    let root = fixture();
    let library = state_directory(&root).join("library").join("m");
    let record = serde_json::json!({
        "version": 1,
        "id": "m",
        "package": "x",
        "file_count": IMPORTED_FILES,
        "total_bytes": IMPORTED_BYTES,
    });
    fs::write(library.join("import.json"), record.to_string()).fixture("record the import");
    build_environment(&root, "p").fixture("a whole library builds");
    delete_environment(&root, "p").fixture("remove the environment");
    fs::remove_file(library.join("source").join("payload").join("new.dat")).fixture("lose a library file");

    let refused = build_environment(&root, "p");

    let message = refused.err().map_or_else(String::new, |err| err.to_string());
    assert!(message.contains("library drifted"), "{message}");
    assert!(!environment_root(&root, "p").exists(), "nothing is built");
    let forced = CowBuildOptions {
        force: ForceMode::Forced,
        ..CowBuildOptions::default()
    };
    build_environment_with_options(&root, "p", forced).fixture("forced, the build goes ahead");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
