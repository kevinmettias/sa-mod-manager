//! `environment refresh` compares a merged file with the merge a build would write now.
//!
//! Only a game with a `ModLoader` layout can be refreshed, so this uses a copy
//! of the GTA San Andreas package with a merge plugin added to it.

use std::fs;
use std::path::Path;
use super::fixture::{
    FIRST_BYTES, JOINED_BYTES, MergeAnswer, SECOND_BYTES, SHARED, environment_root, plugin_declaration, read,
    write_library_mod, write_two_mod_default_profile,
};
use crate::harness::{run_with_env, temp_root};

const PLUGIN: &str = "gta-sa.test-joiner";

fn copy_folder(from: &Path, to: &Path)
{
    fs::create_dir_all(to).expect("create package folder");
    for entry in fs::read_dir(from).expect("list package folder")
    {
        let entry = entry.expect("read package entry");
        let target = to.join(entry.file_name());
        if entry.path().is_dir()
        {
            copy_folder(&entry.path(), &target);
        }
        else
        {
            fs::copy(entry.path(), target).expect("copy package file");
        }
    }
}

#[test]
fn a_refresh_accepts_the_merge_a_build_would_write_and_no_other()
{
    let root = temp_root("merge-refresh");
    let packages = root.join("packages");
    copy_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("packages"), &packages);
    let package = packages.join("gta-sa");
    let declarations = fs::read_to_string(package.join("plugins.toml")).expect("read plugin declarations");
    fs::write(
        package.join("plugins.toml"),
        format!("{declarations}\n{}", plugin_declaration(PLUGIN)),
    )
    .expect("declare the merge plugin");
    let module = package.join("plugins").join(format!("{PLUGIN}.wasm"));
    fs::create_dir_all(package.join("plugins")).expect("create plugin folder");
    fs::write(&module, MergeAnswer::Joined.module()).expect("write merge plugin");
    let game = root.join("Game");
    fs::create_dir_all(game.join("modloader")).expect("create game folder");
    fs::write(game.join("gta_sa.exe"), b"exe").expect("write game executable");
    fs::write(game.join("modloader").join("modloader.ini"), b"[Folder.Config]\n").expect("write loader settings");
    write_library_mod(&game, "first", &[(SHARED, FIRST_BYTES)]);
    write_library_mod(&game, "second", &[(SHARED, SECOND_BYTES)]);
    write_two_mod_default_profile(&game, serde_json::json!({}));
    let game_arg = game.display().to_string();
    let packages_arg = packages.display().to_string();
    let config_arg = root.join("manager-config.json").display().to_string();
    let env = [
        ("SA_MOD_MANAGER_PACKAGE_ROOTS", packages_arg.as_str()),
        ("SA_MOD_MANAGER_CONFIG", config_arg.as_str()),
    ];
    let refresh = || -> Option<String>
    {
        let output = run_with_env(&root, &["environment", "refresh", "default", "--json", "--game", &game_arg], &env);
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("parse refresh report");
        return report
            .pointer("/rebuild_reason")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string);
    };
    run_with_env(&root, &["environment", "build", "default", "--force", "--game", &game_arg], &env);
    assert_eq!(read(&environment_root(&game).join(SHARED)), JOINED_BYTES);

    assert_eq!(refresh(), None, "the environment holds the merge a build would write");

    fs::write(&module, MergeAnswer::Fixed(r#"{"merged":false}"#).module()).expect("replace merge plugin");
    let reason = refresh().expect("the merge would no longer be written");
    assert!(reason.contains(SHARED), "the reason names the merged file: {reason}");
    fs::remove_dir_all(&root).expect("remove fixture");
}
