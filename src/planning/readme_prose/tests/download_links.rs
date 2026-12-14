//! A readme download link becomes a requirement, never a copy, and never overrides a resolved copy.

use crate::prelude::{PathBuf, ReadmeAction, analyze_package, env, fs, unix_now};
use super::*;
use super::super::external_download_url;

#[test]
fn an_external_download_is_a_requirement_not_a_copy()
{
    let root: PathBuf = env::temp_dir().join(format!(
        "sa-mod-manager-external-download-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create fixture");
    fs::write(root.join("GTAV.exe"), b"exe").expect("write fixture");
    let package = root.join("external.zip");
    write_zip_package(
        &package,
        &[
            (
                "readme.txt",
                "FIRST, use this mod and install it.\nhttps://example.com/gameconfig\n",
            ),
            ("payload/data.dat", "x"),
        ],
    );
    let report = analyze_package(&package, &root).expect("analyze package");
    assert!(
        report.readme_instructions.iter().any(|instruction| {
            instruction.action == ReadmeAction::Requires
                && instruction
                    .target
                    .as_deref()
                    .is_some_and(|target| target.contains("example.com/gameconfig"))
        }),
        "the link becomes the requirement: {texts:?}",
        texts = report
            .readme_instructions
            .iter()
            .map(|instruction| {
                (
                    instruction.text.as_str(),
                    instruction.action.to_string(),
                    instruction.target.as_deref(),
                )
            })
            .collect::<Vec<_>>()
    );
    assert!(
        !report.readme_instructions.iter().any(|instruction| {
            instruction.action == ReadmeAction::Copy && instruction.text.contains("FIRST")
        }),
        "a download is not a copy of package content"
    );
    crate::test_support::remove_fixture_tree(&root);
}

#[test]
fn a_download_link_after_a_resolved_copy_does_not_override_it()
{
    let root: PathBuf = env::temp_dir().join(format!(
        "sa-mod-manager-copy-with-link-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create fixture");
    fs::write(root.join("GTAV.exe"), b"exe").expect("write fixture");
    let package = root.join("copy-link.zip");
    write_zip_package(
        &package,
        &[
            (
                "readme.txt",
                "Copy the preset folder to your game folder.\nhttps://example.com/extra\n",
            ),
            ("preset/settings.ini", "x"),
        ],
    );
    let report = analyze_package(&package, &root).expect("analyze package");
    let copy = report
        .readme_instructions
        .iter()
        .find(|instruction| instruction.action == ReadmeAction::Copy)
        .expect("the copy is kept");
    assert!(
        copy.source
            .as_deref()
            .is_some_and(|source| source.ends_with("preset")),
        "the named package folder stays the source: {copy_text:?}",
        copy_text = copy.text
    );
    assert!(
        !report.readme_instructions.iter().any(|instruction| {
            instruction.action == ReadmeAction::Requires
                && instruction
                    .target
                    .as_deref()
                    .is_some_and(|target| target.contains("example.com"))
        }),
        "a trailing link does not turn a resolved copy into a requirement"
    );
    crate::test_support::remove_fixture_tree(&root);
}

#[test]
fn a_link_keeps_none_of_the_sentence_around_it()
{
    // The end of a link was trimmed only until a character a URL may hold,
    // and `.` is one: "(see https://…/mods/45?tab=files)." kept `).`, and a
    // repository linked at the end of a sentence was named `repo.`. The
    // update source stored that text as the mod's page.
    for (line, url) in a_link_keeps_none_of_the_sentence_around_it_cases()
    {
        assert_eq!(external_download_url(line, None).as_deref(), Some(url), "{line}");
    }
}

/// Cases for `a_link_keeps_none_of_the_sentence_around_it`, declared apart from the logic that reads them.
fn a_link_keeps_none_of_the_sentence_around_it_cases() -> Vec<(&'static str, &'static str)>
{
    return vec![
        (
            "Download updates (https://www.nexusmods.com/gtasanandreas/mods/45?tab=files).",
            "https://www.nexusmods.com/gtasanandreas/mods/45?tab=files",
        ),
        ("Source code: https://github.com/owner/mymod.", "https://github.com/owner/mymod"),
        ("Get it from https://example.com/file.zip!", "https://example.com/file.zip"),
        ("Is it at https://example.com/page?", "https://example.com/page"),
        ("<https://example.com/x>", "https://example.com/x"),
        ("See https://en.wikipedia.org/wiki/Mod_(video_games) for more", "https://en.wikipedia.org/wiki/Mod_(video_games)"),
        ("see https://openiv.com/ for details.", "https://openiv.com/"),
    ];
}
