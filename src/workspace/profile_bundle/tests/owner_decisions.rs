//! A shared bundle cannot carry its exporter's online consent, outside launcher or save folders; the owner's own snapshot keeps them.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn an_imported_bundle_never_carries_its_exporters_online_consent()
{
    // Running a modded game online is a risk only its owner can accept.
    // The bundle carried the exporter's acceptance, so a shared profile
    // launched online with mods without its new owner ever being asked.
    let root = bundle_root("online-consent");
    write_empty_profile(&root, "portable");
    crate::workspace::set_profile_online_risk_acknowledged(&root, "portable", ProfileModActivation::Enabled)
        .fixture("acknowledge");
    let export = export_profile_bundle(&root, "portable", None).fixture("export");

    import_profile_bundle(BundleImportRequest {
    game_root: &root,
    bundle_path: Path::new(&export.path),
    name_override: Some("shared"),
    force: false,
    activate: false,
})
        .fixture("import");
    assert!(
        !crate::workspace::is_profile_online_risk_acknowledged(&root, "shared"),
        "the importer has not accepted the risk"
    );

    // Restoring the owner's own pre-update snapshot keeps their consent.
    import_profile_bundle_keeping(
        &root,
        ProfileBundleRequest {
            bundle_path: Path::new(&export.path),
            name_override: Some("portable"),
            force: true,
            activate: false,
        },
        &BTreeSet::new(),
    )
    .fixture("restore snapshot");
    assert!(crate::workspace::is_profile_online_risk_acknowledged(&root, "portable"));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_shared_bundle_cannot_choose_a_program_outside_the_game_to_launch()
{
    // Which program Play starts is the owner's decision. A shared bundle
    // carried its exporter's launcher, and the launcher may be any
    // absolute path (or a relative one climbing out with `..`), so a
    // bundle naming a shell with arguments ran a command on the
    // importer's machine the first time they pressed Play.
    let root = bundle_root("shared-launcher");
    write_empty_profile(&root, "portable");
    let outside = std::env::current_exe().fixture("an executable outside the game folder");
    let share = |launcher: &str, name: &str| {
        crate::workspace::set_profile_launch_executable(&root, "portable", Some(launcher.to_string()))
            .fixture("set launcher");
        let export = export_profile_bundle(&root, "portable", None).fixture("export");
        let imported = import_profile_bundle(BundleImportRequest {
            game_root: &root,
            bundle_path: Path::new(&export.path),
            name_override: Some(name),
            force: false,
            activate: false,
        })
        .fixture("import");
        let kept = crate::workspace::profile_launch_executable(&root, name).fixture("read launcher");
        return (imported, kept, export.path);
    };

    let outside_text = outside.display().to_string();
    for (launcher, name) in shared_launcher_cases(&outside_text)
    {
        let (imported, kept, _) = share(launcher, name);
        assert_eq!(kept, None, "{launcher} is not carried into the importer's profile");
        assert_eq!(imported.dropped_launcher.as_deref(), Some(launcher), "the import names what it dropped");
    }

    let (imported, kept, _) = share("launcher/play.exe", "inside");
    assert_eq!(kept.as_deref(), Some("launcher/play.exe"), "one of the game's own programs travels");
    assert_eq!(imported.dropped_launcher, None);

    // Restoring the owner's own snapshot keeps their own choice.
    let (_, _, snapshot) = share(&outside_text, "absolute-again");
    import_profile_bundle_keeping(
        &root,
        ProfileBundleRequest {
            bundle_path: Path::new(&snapshot),
            name_override: Some("portable"),
            force: true,
            activate: false,
        },
        &BTreeSet::new(),
    )
    .fixture("restore snapshot");
    assert_eq!(
        crate::workspace::profile_launch_executable(&root, "portable").fixture("read launcher"),
        Some(outside_text.clone())
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// How many launcher spellings the fixture tries.
pub(super) const SHARED_LAUNCHER_COUNT: usize = 2;

/// The launcher values the bundle fixture tries: an absolute outside path and
/// one that climbs out of the game folder.
pub(super) fn shared_launcher_cases(outside: &str) -> [(&str, &'static str); SHARED_LAUNCHER_COUNT]
{
return [(outside, "absolute"), ("../../outside.exe", "climbing")];
}

pub(super) const SAVE_RETENTION: usize = 3;

#[test]
fn a_shared_bundle_does_not_carry_its_exporters_save_folders()
{
    // A profile's save policy can name the folder its saves are read from
    // and the folder its snapshots go to: paths on the exporter's
    // machine. A shared bundle carried both, so the importer's runs
    // snapshotted the exporter's save folder, not their own (which went
    // without a backup), and wrote snapshots wherever the exporter kept
    // theirs.
    let root = bundle_root("shared-save-folders");
    write_empty_profile(&root, "portable");
    let exporter = root.join("exporter");
    crate::workspace::set_profile_save_policy(
        &root,
        "portable",
        &crate::workspace::SavePolicyOverrides {
            mode: Some(SaveBackupMode::Snapshot),
            save_root: Some(exporter.join("GTA San Andreas User Files")),
            backup_dir: Some(exporter.join("save backups")),
            retention: Some(SAVE_RETENTION),
        },
    )
    .fixture("set the save policy");
    let export = export_profile_bundle(&root, "portable", None).fixture("export");
    let saved_policy = |name: &str| {
        let path = state_directory(&root).join("profiles").join(format!("{name}.json"));
        let profile = read_profile_json(&path).fixture("read the profile");
        return profile.extra.get("save_policy").cloned().unwrap_or_default();
    };

    let imported = import_profile_bundle(BundleImportRequest {
        game_root: &root,
        bundle_path: Path::new(&export.path),
        name_override: Some("shared"),
        force: false,
        activate: false,
    })
    .fixture("import");
    // literal: allow: the fixture value is the specimen under judgment
    assert_eq!(imported.dropped_save_folders.len(), 2, "the import names what it dropped");

    let shared = saved_policy("shared");
    assert!(shared.get("save_root").is_none(), "the exporter's save folder stays theirs: {shared}");
    assert!(shared.get("backup_dir").is_none(), "the exporter's snapshot folder stays theirs: {shared}");
    assert_eq!(shared.get("mode").and_then(serde_json::Value::as_str), Some("snapshot"), "{shared}");
    assert_eq!(
        shared.get("retention").and_then(serde_json::Value::as_u64),
        u64::try_from(SAVE_RETENTION).ok(),
        "{shared}"
    );

    // Restoring the owner's own snapshot keeps their own folders.
    import_profile_bundle_keeping(
        &root,
        ProfileBundleRequest {
            bundle_path: Path::new(&export.path),
            name_override: Some("restored"),
            force: false,
            activate: false,
        },
        &BTreeSet::new(),
    )
    .fixture("restore snapshot");
    let restored = saved_policy("restored");
    assert!(restored.get("save_root").is_some(), "{restored}");
    assert!(restored.get("backup_dir").is_some(), "{restored}");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
