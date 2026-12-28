//! Tests for classifying the lines of `modloader.log`.

use sa_mod_manager_game_doctors::{LogLineRole, classify_log_line};

#[test]
fn known_benign_log_lines_are_suppressed()
{
    let unhandled = classify_log_line(
        "No handler or callme for file \"modloader/a/readme.txt\"",
        LogLineRole::Warning,
    );
    assert_eq!(
        unhandled.severity,
        sa_mod_manager_game_doctors::Severity::Info
    );
    assert!(unhandled.suppressed);

    let rosa = classify_log_line(
        "[ASI] Failed to load module \"simplelimitadjuster_imgfiles.asi\"",
        LogLineRole::Error,
    );
    assert_eq!(
        rosa.severity,
        sa_mod_manager_game_doctors::Severity::Warning
    );
    assert!(!rosa.suppressed);
}
