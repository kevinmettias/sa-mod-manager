//! Tests that installer payloads and `OpenIV` packages are recognized as packages import refuses.

use super::*;

#[test]
fn openiv_assembly_is_recognized()
{
    let entries = vec![
        PackageEntry {
            path: "assembly.xml".to_string(),
            size: 1,
            is_dir: false,
        },
        PackageEntry {
            path: "content/vehicle.wdr".to_string(),
            size: 1,
            is_dir: false,
        },
    ];
    assert!(is_openiv_package(&entries));
    assert!(!is_openiv_package(&[PackageEntry {
        path: "plugins/Mod.asi".to_string(),
        size: 1,
        is_dir: false,
    }]));
}

pub(super) fn fixture_entry(path: &str) -> PackageEntry
{
    return PackageEntry {
        path: path.to_string(),
        size: 1,
        is_dir: false,
    };
}

#[test]
fn an_installer_must_lack_mod_content_including_media()
{
    // A setup payload with nothing installable stays refused.
    assert!(is_installer_payload(&[
        fixture_entry("Setup.exe"),
        fixture_entry("license.txt"),
    ]));
    // A bundled game executable beside audio content is a mod package, not
    // an installer.
    assert!(!is_installer_payload(&[
        fixture_entry("to SA folder/gta_sa.exe"),
        fixture_entry("to modloader/Sounds/bank_001.wav"),
    ]));
    assert!(!is_installer_payload(&[
        fixture_entry("Setup.exe"),
        fixture_entry("data/vehicle.dds"),
    ]));
}

#[test]
fn installer_only_payload_is_refused_but_installer_plus_mod_content_is_not()
{
    let entry = |path: &str| PackageEntry {
        path: path.to_string(),
        size: 0,
        is_dir: false,
    };
    assert!(is_installer_payload(&[
        entry("10034-dyrki-ot-pul.exe"),
        entry("10034-dyrki-ot-pul.mmrc"),
    ]));
    assert!(!is_installer_payload(&[
        entry("setup.exe"),
        entry("Readme (or die).txt"),
        entry("mod/CLEO/script.cs"),
    ]));
    assert!(!is_installer_payload(&[entry("modloader/Example/a.dff")]));
}
