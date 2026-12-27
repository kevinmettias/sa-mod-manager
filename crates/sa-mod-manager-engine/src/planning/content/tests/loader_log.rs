//! Tests for summarizing modloader.log.

use crate::prelude::FixtureValue;
use super::super::parse_folder_loader_log;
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
