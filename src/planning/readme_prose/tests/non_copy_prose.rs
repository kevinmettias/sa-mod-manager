//! Install prose, changelogs, installer UI steps and archive insertions that are not package copies.

use crate::prelude::{PathBuf, ReadmeAction, analyze_package, env, fs, unix_now};
use super::*;

#[test]
fn prose_that_mentions_install_is_not_an_install_step()
{
    let root: PathBuf = env::temp_dir().join(format!(
        "sa-mod-manager-install-prose-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create fixture");
    fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
    let package = root.join("prose.zip");
    write_zip_package(
        &package,
        &[
            (
                "readme.txt",
                "# Your coop partner will look like he also installed this mod
Install Instructions
Copy the payload folder to the game root.
",
            ),
            ("payload/data.dat", "x"),
        ],
    );
    let report = analyze_package(&package, &root).expect("analyze package");
    let texts: Vec<&str> = report
        .readme_instructions
        .iter()
        .map(|instruction| instruction.text.as_str())
        .collect();
    assert!(
        report
            .readme_instructions
            .iter()
            .any(|instruction| instruction.action == ReadmeAction::Copy),
        "the real copy is kept: {texts:?}"
    );
    assert!(
        !texts
            .iter()
            .any(|text| text.contains("coop partner") || text == &"Install Instructions"),
        "'installed' as a state and an 'Install Instructions' title are not steps: {texts:?}"
    );
    crate::test_support::remove_fixture_tree(&root);
}

#[test]
fn a_changelog_is_not_installation_guidance()
{
    let root: PathBuf = env::temp_dir().join(format!(
        "sa-mod-manager-changelog-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create fixture");
    fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
    let package = root.join("changelog.zip");
    write_zip_package(
        &package,
        &[
            ("readme.txt", "Copy the payload folder to the game root.
"),
            (
                "Changelog.txt",
                "FIX: victims that needed saving no longer go missing.
Copy the old folder to the museum.
",
            ),
            ("payload/data.dat", "x"),
        ],
    );
    let report = analyze_package(&package, &root).expect("analyze package");
    let texts: Vec<&str> = report
        .readme_instructions
        .iter()
        .map(|instruction| instruction.text.as_str())
        .collect();
    assert!(
        texts.iter().any(|text| text.contains("payload")),
        "the readme instruction is kept: {texts:?}"
    );
    assert!(
        texts
            .iter()
            .all(|text| !text.contains("victims") && !text.contains("museum")),
        "a changelog line is not an instruction: {texts:?}"
    );
    crate::test_support::remove_fixture_tree(&root);
}

#[test]
fn installer_ui_and_desktop_edits_are_not_copy_steps()
{
    let root: PathBuf = env::temp_dir().join(format!(
        "sa-mod-manager-installer-prose-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create fixture");
    fs::write(root.join("GTAV.exe"), b"exe").expect("write fixture");
    let package = root.join("installer-prose.zip");
    write_zip_package(
        &package,
        &[
            (
                "readme.txt",
                "Select the CityLights OIV file > 'Open' > 'Install'.
Extract dlclist.xml to your desktop and edit it.
Copy the payload folder to the game root.
",
            ),
            ("payload/data.dat", "x"),
        ],
    );
    let report = analyze_package(&package, &root).expect("analyze package");
    let texts: Vec<&str> = report
        .readme_instructions
        .iter()
        .map(|instruction| instruction.text.as_str())
        .collect();
    assert!(
        texts.iter().any(|text| text.contains("payload folder")),
        "the real copy is kept: {texts:?}"
    );
    assert!(
        texts
            .iter()
            .all(|text| !text.contains("CityLights OIV") && !text.contains("desktop")),
        "installer UI and desktop editing are not package copies: {texts:?}"
    );
    crate::test_support::remove_fixture_tree(&root);
}

#[test]
fn an_unquoted_oiv_and_a_drag_into_an_opened_archive_are_not_copies()
{
    let root: PathBuf = env::temp_dir().join(format!(
        "sa-mod-manager-oiv-archive-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create fixture");
    fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
    let package = root.join("oiv.zip");
    write_zip_package(
        &package,
        &[
            (
                "readme.txt",
                r#"Just put Example.oiv into the tool.
Open resident.rpf located in \pc\audio\Sfx
Drag & drop contents of the Sounds folder into the archive.
"#,
            ),
            ("Example.oiv", "oiv"),
            ("Sounds/x.wav", "wav"),
        ],
    );
    let report = analyze_package(&package, &root).expect("analyze package");
    assert!(
        report.readme_instructions.iter().all(|instruction| {
            instruction.action != ReadmeAction::Copy
                || instruction.target.as_deref() != Some(".")
                || instruction.source.as_deref().is_none()
        }),
        "an installer and an archive insertion are not loose copies: {:?}",
        report
            .readme_instructions
            .iter()
            .map(|instruction| (instruction.source.as_deref(), instruction.target.as_deref()))
            .collect::<Vec<_>>()
    );
    crate::test_support::remove_fixture_tree(&root);
}
