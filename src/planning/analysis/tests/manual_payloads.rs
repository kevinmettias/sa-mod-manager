//! Tests for archive assets no install root covers, reported as manual payload steps.

use crate::prelude::FixtureValue;
use crate::prelude::*;
use super::*;

#[test]
fn uncovered_archive_assets_are_reported_as_manual_payloads()
{
    let root = test_root("manual_payloads");
    fs::write(root.join("GTAIV.exe"), b"exe")
        .fixture("the test fixture is created before this assertion reads it");
    let package = root.join("img.zip");
    write_zip_package(
        &package,
        &[
            ("radar.img", "img"),
            ("plugins/NoCursorEscape.asi", "asi"),
            ("README.txt", "Drop the img into the game."),
        ],
    );

    let report = analyze_package(&package, &root)
        .fixture("the test fixture is created before this assertion reads it");

    let [payload] = report.manual_payloads.as_slice() else {
        panic!("expected one manual payload, got {:?}", report.manual_payloads);
    };
    assert_eq!(payload.path, "radar.img");
    assert_eq!(payload.tool, "OpenIV");
    remove_directory_if_exists(&root)
        .fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn gta_iv_update_overlay_archives_install_instead_of_waiting_for_openiv()
{
    // Fusion Fix ships its own archives under update/; reporting them as
    // OpenIV steps left every profile with a half-installed Fusion Fix.
    let root = test_root("update_overlay");
    fs::write(root.join("GTAIV.exe"), b"exe")
        .fixture("the test fixture is created before this assertion reads it");
    let package = root.join("fusionfix.zip");
    write_zip_package(
        &package,
        &[
            ("plugins/GTAIV.EFLC.FusionFix.asi", "asi"),
            ("update/common/data/hud.dat", "dat"),
            ("update/GTAIV.EFLC.FusionFix/GTAIV.EFLC.FusionFix.img", "img"),
            ("update/GTAIV.EFLC.FusionFix/IV/GTAIV.FusionFix.img", "img"),
            ("update/pc/textures/skydome.wtd", "wtd"),
            ("update/Fixes/Install.oiv", "oiv"),
        ],
    );

    let report = analyze_package(&package, &root)
        .fixture("the test fixture is created before this assertion reads it");
    let manual: Vec<&str> = report
        .manual_payloads
        .iter()
        .map(|payload| payload.path.as_str())
        .collect();
    assert_eq!(
        manual,
        vec!["update/Fixes/Install.oiv"],
        "only the OpenIV package is a tool step"
    );

    let options = crate::prelude::CommandOptions {
        game_root: root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let plan = crate::prelude::build_install_plan(&report, &options);
    let target_of = |source: &str| {
        return plan
            .operations
            .iter()
            .find(|operation| operation.source_root == source)
            .map(|operation| (operation.target_root.clone(), operation.target_kind.clone()));
    };
    let sources: Vec<&str> = plan
        .operations
        .iter()
        .map(|operation| operation.source_root.as_str())
        .collect();
    let update = root.join("update");
    assert_eq!(
        target_of("update/GTAIV.EFLC.FusionFix"),
        Some((
            update.join("GTAIV.EFLC.FusionFix"),
            crate::prelude::TargetKind::DIRECT_MANAGED
        )),
        "Fusion Fix's archives land in its update/ folder: {sources:?}"
    );
    assert_eq!(
        target_of("update/pc/textures"),
        Some((
            update.join("pc").join("textures"),
            crate::prelude::TargetKind::DIRECT_MANAGED
        )),
        "a loose texture keeps its update/pc/textures path"
    );
    remove_directory_if_exists(&root)
        .fixture("the test fixture is created before this assertion reads it");
}
