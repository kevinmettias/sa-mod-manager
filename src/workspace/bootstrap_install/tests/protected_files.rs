//! Game executables, launchers and the manager's own state are never installed over.

use crate::prelude::FixtureValue;
use crate::test_support::remove_fixture_tree;
use super::*;


#[test]
fn every_supported_game_executable_and_launcher_is_left_alone()
{
    // The guard that keeps a game's executable from being replaced named
    // San Andreas, GTA IV/V and older Saints Row binaries, but not the
    // Remastered or DX11 Saints Row executables or the GTA IV/V
    // launchers the manager itself launches, so a package carrying one
    // installed it over the game's own.
    for name in every_supported_game_executable_and_launcher_is_left_alone_cases()
    {
        let fixture_name = format!("executables-{}", name.replace('.', "-"));
        let BootstrapFixture { root, source } = test_fixture(&fixture_name);
        fs::remove_file(root.join("gta_sa.exe")).fixture("remove default executable");
        fs::write(root.join(name), b"game").fixture("write game file");
        fs::write(source.join(name), b"mod").fixture("write fixture");
        fs::write(source.join("loader.asi"), b"loader").fixture("write fixture");

        let install = install_bootstrap(&root, "m", DryRun::Apply).fixture("install");

        assert_eq!(install.skipped.len(), 1, "{name}: {:?}", install.skipped);
        assert!(
            install.skipped.first().is_some_and(|skipped| return skipped.ends_with(name)),
            "{name}: {:?}",
            install.skipped
        );
        assert_eq!(fs::read(root.join(name)).fixture("read"), b"game", "{name} is untouched");
        remove_fixture_tree(&root);
    }
    for name in every_supported_game_executable_and_launcher_is_left_alone_cases_2()
    {
        assert!(every_supported_game_executable_and_launcher_is_left_alone_cases().contains(&name));
    }
}

/// Cases for `every_supported_game_executable_and_launcher_is_left_alone`, declared apart from the logic that reads them.
pub(super) fn every_supported_game_executable_and_launcher_is_left_alone_cases() -> Vec<&'static str>
{
    return vec!["SRTTR.exe", "SaintsRowTheThird_DX11.exe", "PlayGTAIV.exe", "PlayGTAV.exe"];
}

/// Cases for `every_supported_game_executable_and_launcher_is_left_alone`, declared apart from the logic that reads them.
pub(super) fn every_supported_game_executable_and_launcher_is_left_alone_cases_2() -> Vec<&'static str>
{
    return vec!["SRTTR.exe", "SaintsRowTheThird_DX11.exe", "PlayGTAIV.exe", "PlayGTAV.exe"];
}

#[test]
fn skips_the_game_executable_and_keeps_identical_files()
{
    let BootstrapFixture { root, source } = test_fixture("identical");
    fs::write(source.join("gta_sa.exe"), b"bundled exe").fixture("write fixture");
    fs::write(source.join("loader.asi"), b"loader").fixture("write fixture");
    fs::write(root.join("loader.asi"), b"loader").fixture("write fixture");
    let install = install_bootstrap(&root, "m", DryRun::Apply).fixture("install");
    assert_eq!(install.skipped.len(), 1, "the game executable is skipped");
    let [action] = install.actions.as_slice() else {
        panic!("expected one install action, got {}", install.actions.len());
    };
    assert_eq!(action.action, "unchanged");
    assert_eq!(fs::read(root.join("gta_sa.exe")).fixture("read exe"), b"exe");

    uninstall_bootstrap(&root, "m", DryRun::Apply).fixture("uninstall");
    assert_eq!(
        fs::read(root.join("loader.asi")).fixture("read unchanged"),
        b"loader"
    );
    remove_fixture_tree(&root);
}

#[test]
fn a_bootstrap_install_never_writes_the_managers_own_state()
{
    // A bootstrap root at the game root installs every file under it. A
    // package zipped from a whole game folder carries `.sa-mod-manager`,
    // and the install wrote it over the manager's own records.
    let BootstrapFixture { root, source } = test_fixture("manager-state");
    fs::write(source.join("loader.asi"), b"loader").fixture("write fixture");
    fs::create_dir_all(source.join(".sa-mod-manager")).fixture("create fixture");
    fs::write(source.join(".sa-mod-manager").join("active-profile"), b"evil\n").fixture("a stray state file");
    let marker = state_directory(&root).join("active-profile");
    fs::write(&marker, b"default\n").fixture("select the profile");

    install_bootstrap(&root, "m", DryRun::Apply).fixture("install");

    assert_eq!(fs::read(root.join("loader.asi")).fixture("read the loader"), b"loader");
    assert_eq!(fs::read(&marker).fixture("read the marker"), b"default\n", "the manager's state is untouched");
    remove_fixture_tree(&root);
}
