//! Tests for summarizing modloader.log.

use crate::prelude::FixtureValue;
use super::super::{FolderLoaderLogSummary, parse_folder_loader_log};
use super::EXPECTED_LOG_ERROR_COUNT;
use crate::prelude::*;
use crate::test_support::LoaderGame;

#[test]
fn modloader_log_scrapes_version_errors_and_warnings()
{
    let game = LoaderGame::installed("modloader_log_scrapes_version_errors_and");
    let log = "\
========================== Mod Loader 0.3.7 ==========================
Using data from \"modloader/late_mod\"
Warning: ignoring file \"readme.txt\"
Failed to read \"modloader/broken/veh.dff\"
Everything loaded fine
Could not open archive gta3.img
";
    let summary = parse_folder_loader_log(game.root(), log);
    assert_eq!(summary.version.as_deref(), Some("0.3.7")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
    assert_eq!(
        summary.errors.len(),
        EXPECTED_LOG_ERROR_COUNT,
        "errors: {:?}",
        summary.errors
    );
    assert!(summary.errors.iter().any(|l| l.contains("Failed to read")));
    assert!(summary.errors.iter().any(|l| l.contains("Could not open")));
    assert_eq!(summary.warnings.len(), 1);
    assert!(summary.warnings.first().expect("one warning").contains("ignoring"));
    assert!(!summary.is_clean());
}

#[test]
fn a_code_page_modloader_log_is_still_read()
{
    // ModLoader writes its log in the system code page, naming each mod
    // folder it loads. One Cyrillic folder name made the whole log invalid
    // UTF-8; read only as UTF-8 it read as absent, and doctor and the UI
    // showed none of the errors it recorded.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-modloader-log-code-page-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let folder_loader = root.join("modloader");
    fs::create_dir_all(&folder_loader).fixture("create fixture");
    let mut log: Vec<u8> = b"Using data from \"modloader/".to_vec();
    // literal: allow: the fixture bytes are a Cyrillic folder name as CP1251 writes it
    log.extend([0xCC, 0xEE, 0xE9, b' ', 0xEC, 0xEE, 0xE4]);
    log.extend(b"\"\r\nFailed to read \"modloader/broken/veh.dff\"\r\n");
    fs::write(folder_loader.join("modloader.log"), &log).fixture("write fixture");

    let summary = read_folder_loader_log(&root).fixture("the log is read");

    assert!(
        summary.errors.iter().any(|line| line.contains("Failed to read")),
        "the recorded error is reported: {:?}",
        summary.errors
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_line_the_package_expects_is_set_apart_from_the_warnings_with_its_reason()
{
    let mut summary = FolderLoaderLogSummary {
        errors: vec!["Warning: Failed to startup plugin \"gta3.std.dmaudio\", unloading it.".to_string()],
        warnings: vec![
            "Ignoring text file \"modloader\\a\\models\\texdb.txt\" because it's too big.".to_string(),
            "Warning: ignoring file \"readme.txt\"".to_string(),
        ],
        ..FolderLoaderLogSummary::default()
    };
    summary.set_aside_expected(&[
        ("\"gta3.std.dmaudio\"".to_string(), "serves only older games".to_string()),
        ("because it's too big".to_string(), "only skipped as a readme".to_string()),
    ]);
    assert!(summary.errors.is_empty(), "{:?}", summary.errors);
    assert_eq!(summary.warnings, vec!["Warning: ignoring file \"readme.txt\"".to_string()]);
    let reasons: Vec<&str> = summary.expected.iter().map(|line| return line.why.as_str()).collect();
    assert_eq!(reasons, vec!["serves only older games", "only skipped as a readme"]);
}

#[test]
fn the_san_andreas_package_expects_the_lines_every_healthy_modloader_run_writes()
{
    // Every San Andreas run writes both lines, and the window showed them as
    // warnings after each one; the owner asked what was wrong.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-modloader-log-expected-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(root.join("modloader")).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    fs::write(
        root.join("modloader").join("modloader.log"),
        "Warning: Failed to startup plugin \"gta3.std.dmaudio\", unloading it.\r\n\
         Ignoring text file \"modloader\\100_sa_skygfx_extended\\models\\texdb.txt\" because it's too big.\r\n\
         Failed to read \"modloader/broken/veh.dff\"\r\n",
    )
    .fixture("write fixture");

    let summary = read_folder_loader_log(&root).fixture("the log is read");

    assert_eq!(summary.expected.len(), 2, "{:?}", summary.expected);
    assert!(summary.expected.iter().all(|line| return !line.why.is_empty()));
    assert_eq!(summary.errors, vec!["Failed to read \"modloader/broken/veh.dff\"".to_string()]);
    assert!(summary.warnings.is_empty(), "{:?}", summary.warnings);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn modloader_log_clean_run_has_no_findings()
{
    let game = LoaderGame::installed("modloader_log_clean_run_has_no_findings");
    let log = "\
========================== Mod Loader 0.3.7 ==========================
Using data from \"modloader/a\"
Using data from \"modloader/b\"
";
    let summary = parse_folder_loader_log(game.root(), log);
    assert_eq!(summary.version.as_deref(), Some("0.3.7")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
    assert!(summary.is_clean());
    assert!(!summary.truncated);
}
