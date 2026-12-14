//! Two files bound for one game file, or one already owned by another install, are refused before anything is written.

use crate::prelude::FixtureValue;
use crate::test_support::remove_fixture_tree;
use super::*;

#[test]
fn two_files_bound_for_one_game_file_are_refused_before_anything_is_written()
{
    // A loader proxy finds only the game root, so `x64/dinput8.dll` and
    // `x86/dinput8.dll` both land on `dinput8.dll`. The second overwrote
    // the first, the record described the first, and uninstall then
    // refused forever, with the user's own dinput8.dll left in a backup.
    let BootstrapFixture { root, source } = test_fixture("one-destination");
    for arch in two_files_bound_for_one_game_file_are_refused_before_anything_is_written_cases()
    {
        fs::create_dir_all(source.join(arch)).fixture("create fixture");
        fs::write(source.join(arch).join("dinput8.dll"), arch.as_bytes()).fixture("write fixture");
    }
    fs::write(root.join("dinput8.dll"), b"user").fixture("write fixture");

    let error = install_bootstrap(&root, "m", DryRun::Apply).expect_err("two files, one destination");

    assert!(error.to_string().contains("dinput8.dll"), "{error}");
    assert_eq!(fs::read(root.join("dinput8.dll")).fixture("read"), b"user", "nothing written");
    assert!(!state_directory(&root).join("bootstrap-installs").join("m.json").exists());
    remove_fixture_tree(&root);
}

/// Cases for `two_files_bound_for_one_game_file_are_refused_before_anything_is_written`, declared apart from the logic that reads them.
pub(super) fn two_files_bound_for_one_game_file_are_refused_before_anything_is_written_cases() -> Vec<&'static str>
{
    return vec!["x64", "x86"];
}

#[test]
fn a_second_provider_must_wait_for_the_recorded_owner_to_be_uninstalled()
{
    let BootstrapFixture { root, source } = test_fixture("ownership");
    fs::write(source.join("loader.asi"), b"first").fixture("write fixture");
    install_bootstrap(&root, "m", DryRun::Apply).fixture("install first provider");

    let source_two = root.join("source2");
    fs::create_dir_all(&source_two).fixture("create fixture");
    fs::write(source_two.join("loader.asi"), b"second").fixture("write fixture");
    let state = state_directory(&root);
    fs::create_dir_all(state.join("mods").join("m2")).fixture("create fixture");
    let config = serde_json::json!({
        "version": 1,
        "id": "m2",
        "package": "x",
        "source_root": source_two.display().to_string(),
        "enabled": true,
        "install_roots": [{
            "source": ".",
            "target": ".",
            "kind": "bootstrap",
            "enabled": true,
            "optional": false
        }]
    });
    fs::write(state.join("mods").join("m2").join("mod.json"), config.to_string())
        .fixture("write fixture");

    let error = install_bootstrap(&root, "m2", DryRun::Apply)
        .expect_err("the recorded owner must be uninstalled first");
    assert!(
        error.to_string().contains("owned by bootstrap install `m`"),
        "{error}"
    );
    assert_eq!(fs::read(root.join("loader.asi")).fixture("read"), b"first");

    uninstall_bootstrap(&root, "m", DryRun::Apply).fixture("uninstall first provider");
    install_bootstrap(&root, "m2", DryRun::Apply).fixture("install second provider");
    assert_eq!(fs::read(root.join("loader.asi")).fixture("read"), b"second");
    uninstall_bootstrap(&root, "m2", DryRun::Apply).fixture("uninstall second provider");
    remove_fixture_tree(&root);
}
