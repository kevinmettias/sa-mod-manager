//! Tests for readme lines attached to manual payloads as evidence, archive destinations and installer choice groups.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn readme_lines_describing_payloads_are_attached_as_evidence()
{
    let root = test_root("payload_evidence");
    fs::write(root.join("GTA5.exe"), b"exe")
        .fixture("the test fixture is created before this assertion reads it");
    let package = root.join("sound-pack.zip");
    write_zip_package(
        &package,
        &[
            ("RSE5.3_StandardFull.oiv", "archive"),
            ("Fivem Files/RESIDENT.rpf", "archive"),
            ("Other Files/thing.dat", "data"),
            (
                "Readme.txt",
                "RSE5.3_StandardFull.oiv => Full Mod\n\
                     Fivem Files Folder => Files necessary for operation in Fivem\n",
            ),
        ],
    );
    let report = analyze_package(&package, &root)
        .fixture("the test fixture is created before this assertion reads it");
    let evidence = |suffix: &str| {
        report
            .manual_payloads
            .iter()
            .find(|payload| payload.path.ends_with(suffix))
            // a panic here is the test's failure signal, and a failed assertion has no caller to recover
            .unwrap_or_else(|| panic!("payload {suffix} is listed"))
            .readme_evidence
            .clone()
    };
    let full_mod = evidence("RSE5.3_StandardFull.oiv").fixture("the oiv has evidence");
    assert!(full_mod.contains("Full Mod"), "evidence: {full_mod}");
    let fivem = evidence("RESIDENT.rpf").fixture("the folder description applies");
    assert!(fivem.contains("Fivem"), "evidence: {fivem}");
    assert!(
        evidence("thing.dat").is_none(),
        "an undescribed payload gets no evidence"
    );
    remove_directory_if_exists(&root)
        .fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn readme_archive_destination_becomes_an_openiv_step()
{
    let root = test_root("readme_archive_destination");
    fs::write(root.join("GTA5.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("config.zip");
    write_zip_package(
        &package,
        &[
            (
                "README.txt",
                "Gameconfig Installation path : Mods/Update/update.rpf/common/data/ back up your gameconfig then change whichever you want.\n",
            ),
            ("Gta Config/For More Mods/2x traffic/gameconfig.xml", "<xml/>"),
            ("Gta Config/For More Mods/2x traffic/notes.txt", "notes"),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let payload = report
        .manual_payloads
        .iter()
        .find(|payload| payload.path.ends_with("gameconfig.xml"))
        .expect("the readme-named file is a manual step");
    assert_eq!(payload.tool, "OpenIV");
    assert!(
        payload.reason.contains("update.rpf/common/data"),
        "the readme destination is carried into the step: {}",
        payload.reason
    );
    let evidence = payload.readme_evidence.as_deref().unwrap_or_default();
    assert!(evidence.contains("README.txt"));
    remove_directory_if_exists(&root)
        .expect("the test fixture is created before this assertion reads it");
}

#[test]
fn sibling_installer_versions_share_a_choice_group()
{
    let root = test_root("installer_choice_group");
    fs::write(root.join("GTA5.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("traffic.zip");
    write_zip_package(
        &package,
        &[
            (
                "README.txt",
                "Then in OpenIV go Tools->Package Installer and select one of the two mod versions to install.",
            ),
            ("Traffic/Realism Version.oiv", "oiv"),
            ("Traffic/Variety Version.oiv", "oiv"),
            ("Traffic/Setup Part One.oiv", "oiv"),
            ("Traffic/Setup Part Two.oiv", "oiv"),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let group = |suffix: &str| {
        report
            .manual_payloads
            .iter()
            .find(|payload| payload.path.ends_with(suffix))
            .and_then(|payload| payload.choice_group.clone())
    };
    let realism = group("Realism Version.oiv");
    assert!(realism.is_some(), "the version pair is a choice");
    assert_eq!(realism, group("Variety Version.oiv"));
    assert!(
        group("Setup Part One.oiv").is_none(),
        "sequential installer parts are cumulative, not alternatives"
    );
    assert!(group("Setup Part Two.oiv").is_none());
    assert!(report
        .context_hints
        .iter()
        .any(|hint| hint.contains("alternative")));
    remove_directory_if_exists(&root)
        .expect("the test fixture is created before this assertion reads it");
}

#[test]
fn generic_folder_names_are_not_readme_evidence()
{
    let root = test_root("evidence_precision");
    fs::write(root.join("GTA5.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("textures.zip");
    write_zip_package(
        &package,
        &[
            ("Main Files/pc/textures/coronas.wtd", "texture"),
            ("Readme.txt", "Optionals/Improvements/HD Blood Textures/Readme.txt: Better looking blood textures.\n"),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let payload = report
        .manual_payloads
        .iter()
        .find(|payload| payload.path.ends_with("coronas.wtd"))
        .expect("the texture is a manual payload");
    assert!(
        payload.readme_evidence.is_none(),
        "a generic folder name must not match prose: {:?}",
        payload.readme_evidence
    );
    remove_directory_if_exists(&root)
        .expect("the test fixture is created before this assertion reads it");
}

#[test]
fn extensionless_file_names_are_not_readme_evidence()
{
    let root = test_root("extensionless_evidence");
    fs::write(root.join("GTA5.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("sounds.zip");
    write_zip_package(
        &package,
        &[
            ("Mod/Sounds/WEAPONS", "audio"),
            ("Mod/Tool.asi", "plugin"),
            (
                "Installation and Info.txt",
                "SupremacyArms offers balanced weapons and new explosion sounds.\n",
            ),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let payload = report
        .manual_payloads
        .iter()
        .find(|payload| payload.path.ends_with("WEAPONS"))
        .expect("the extensionless file is a manual payload");
    assert!(
        payload.readme_evidence.is_none(),
        "an ordinary word is not evidence: {:?}",
        payload.readme_evidence
    );
    remove_directory_if_exists(&root)
        .expect("the test fixture is created before this assertion reads it");
}
