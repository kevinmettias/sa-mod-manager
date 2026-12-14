//! Tests for classifying the lines of `modloader.log`.

use super::*;
use crate::workspace::doctor::modloader_log::{LogLineRole, classify_log_line};

#[test]
fn known_benign_log_lines_are_suppressed()
{
    let dmaudio = classify_log_line(
        "Warning: Failed to startup plugin \"gta3.std.dmaudio\"",
        LogLineRole::Warning,
    );
    assert_eq!(dmaudio.severity, Severity::Info);
    assert!(dmaudio.suppressed);

    let rosa = classify_log_line(
        "[ASI] Failed to load module \"simplelimitadjuster_imgfiles.asi\"",
        LogLineRole::Error,
    );
    assert_eq!(rosa.severity, Severity::Warning);
    assert!(!rosa.suppressed);
}
