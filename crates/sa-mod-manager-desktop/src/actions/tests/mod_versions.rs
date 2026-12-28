//! Tests of a mod version rollback rebuilding the environment it changes.

use crate::prelude::FixtureValue;
use crate::prelude::*;
use crate::window::ManagerWindow;
use super::*;

#[test]
fn a_version_rollback_on_the_ui_rebuilds_the_environment_it_changes()
{
    // The rollback held the run lock while it rebuilt the active
    // profile's environment, and the rebuild takes that lock too: it was
    // refused as "another run is already in progress" and the environment
    // kept launching the version the user had just rolled back.
    let root = test_root("ui_rollback_env");
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).fixture("game");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("exe");
    let package = root.join("Pack");
    let payload = package.join("modloader").join("pack").join("a.dff");
    fs::create_dir_all(payload.parent().fixture("payload dir")).fixture("payload dir");
    fs::write(&payload, b"one").fixture("version one");
    let options = CommandOptions {
        game_root: game_root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let import = || {
        crate::workspace::import_package_with_options(
            &package,
            // literal: allow: the fixture value is the specimen under judgment
            &options,
            crate::workspace::OptionSelection::DeclaredOnly,
            crate::workspace::RootRefresh::Keep,
        )
        .fixture("import");
    };
    import();
    let mod_id = package_id(&package);
    let config = state_directory(&game_root).join("mods").join(&mod_id).join("mod.json");
    crate::workspace::add_mod_to_profile_json(&game_root, "default", &config).fixture("add to profile");
    fs::write(&payload, b"two").fixture("version two");
    import();
    let built = crate::workspace::build_environment_with_options(&game_root, "default", crate::workspace::CowBuildOptions::default())
        .fixture("build");
    let deployed = sa_mod_manager_engine::parsing::collect_files_recursive(Path::new(&built.environment_root))
        .fixture("list the environment")
        .into_iter()
        .find(|file| file.file_name().is_some_and(|name| name == "a.dff"))
        .fixture("the mod is deployed");
    assert_eq!(fs::read_to_string(&deployed).fixture("deployed"), "two");
    let key = list_mod_versions(&game_root, &mod_id)
        .fixture("versions")
        .last()
        .fixture("a captured version")
        .key
        .clone();
    let mut ui = ManagerWindow::new(game_root.clone(), test_preferences());

    ui.rollback_mod_now(&mod_id, &key);

    assert_eq!(
        fs::read_to_string(&deployed).fixture("deployed after rollback"),
        "one",
        "the environment launches the restored version: {}",
        ui.status
    );
    remove_directory_if_exists(&root).fixture("remove fixture");
}
