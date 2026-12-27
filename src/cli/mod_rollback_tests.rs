//! Tests that a mod rollback rebuilds the default profile's environment when no profile was ever chosen.

use crate::prelude::FixtureValue;

#[test]
fn a_mod_rollback_rebuilds_the_default_profiles_environment_when_none_was_chosen()
{
    // With no profile ever selected the default profile is the active
    // one, but the rollback read the active-profile marker itself and,
    // finding none, skipped the rebuild: the built environment kept
    // launching the version the user had just rolled back.
    use std::fs;
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-rollback-env-{}-{}",
        std::process::id(),
        crate::prelude::unix_now()
    ));
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).fixture("game");
    // literal: allow: the fixture value is the specimen under judgment
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("exe");
    let package = root.join("Pack");
    let payload = package.join("modloader").join("pack").join("a.dff");
    fs::create_dir_all(payload.parent().fixture("payload dir")).fixture("payload dir");
    fs::write(&payload, b"one").fixture("version one");
    let options = crate::prelude::CommandOptions {
        game_root: game_root.clone(),
        profile: "default".to_string(),
        includes: std::collections::BTreeSet::new(),
        excludes: std::collections::BTreeSet::new(),
        write_manifest: false,
    };
    let import = || {
        crate::workspace::import_package_with_options(
            &package,
            &options,
            crate::workspace::OptionSelection::DeclaredOnly,
            crate::workspace::RootRefresh::Keep,
        )
        .fixture("import");
    };
    import();
    let mod_id = crate::prelude::package_id(&package);
    let config = crate::prelude::state_directory(&game_root).join("mods").join(&mod_id).join("mod.json");
    crate::workspace::add_mod_to_profile_json(&game_root, "default", &config).fixture("add to profile");
    fs::write(&payload, b"two").fixture("version two");
    import();
    let built = crate::workspace::build_environment_with_options(&game_root, "default", crate::workspace::CowBuildOptions::default())
        .fixture("build");
    // The environment names ModLoader folders by priority (`100_pack`).
    let deployed = crate::prelude::collect_files_recursive(std::path::Path::new(&built.environment_root))
        .fixture("list the environment")
        .into_iter()
        .find(|file| file.file_name().is_some_and(|name| name == "a.dff"))
        .fixture("the mod is deployed");
    assert_eq!(fs::read_to_string(&deployed).fixture("deployed"), "two");
    assert!(
        !crate::prelude::state_directory(&game_root).join("active-profile").exists(),
        "no profile was ever selected"
    );

    super::handle_mod_rollback_command(vec![
        mod_id.clone(),
        "--yes".to_string(),
        "--game".to_string(),
        game_root.display().to_string(),
    ])
    .fixture("roll back");

    assert_eq!(
        fs::read_to_string(&deployed).fixture("deployed after rollback"),
        "one",
        "the environment launches the restored version"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}
