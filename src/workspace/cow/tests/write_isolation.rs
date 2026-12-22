//! Tests that a build leaves the base install alone: copies, block clones, hashed hardlinks and the free-space preflight.

use crate::model::CowEntryKind;
use crate::prelude::FixtureValue;
use super::*;

#[test]
fn builds_a_separate_root_and_leaves_the_base_alone()
{
    let root = fixture();
    let base_before = sha256_file(&root.join("data").join("base.dat")).fixture("hash base");
    let report = build_environment(&root, "p").fixture("build");
    // Two payload files plus the activated modloader.ini.
    assert_eq!(report.stats.overlay_files, SAMPLE_OVERLAY_COUNT);
    let env = environment_root(&root, "p");
    assert_eq!(
        fs::read_to_string(env.join("data").join("mod.dat")).fixture("read overlay"),
        "modded"
    );
    assert_eq!(
        fs::read_to_string(env.join("data").join("new.dat")).fixture("read overlay"),
        "new"
    );
    assert_eq!(
        fs::read_to_string(env.join("data").join("base.dat")).fixture("read base"),
        "base"
    );
    assert_eq!(
        sha256_file(&root.join("data").join("base.dat")).fixture("hash base"),
        base_before
    );
    let ini = fs::read_to_string(env.join("modloader").join("modloader.ini"))
        .fixture("read environment ini");
    assert!(ini.contains("Profile = SAMM_p"), "{ini}");
    assert!(ini.contains("[Profiles.SAMM_p.Config]"), "{ini}");
    // The default build never copies the game's large read-only assets: it
    // block-clones them where the volume can, and hardlinks them where it
    // cannot. A full copy of the game per profile (24 GB for GTA IV) filled
    // the disk. What the game or a tool may write is always a real copy.
    let manifest = read_manifest(&root, "p").fixture("manifest").fixture("written manifest");
    let kind_of = |name: &str| {
        return manifest
            .base
            .iter()
            .find(|entry| entry.path.ends_with(name))
            .map(|entry| entry.kind);
    };
    let shared = kind_of("bar.img").fixture("shared asset kind");
    assert!(
        matches!(shared, CowEntryKind::Link | CowEntryKind::Clone),
        "the asset is shared: {shared}"
    );
    assert_eq!(
        kind_of("base.dat"),
        Some(CowEntryKind::Copy),
        "a data table the game may rewrite is a copy"
    );
    fs::write(env.join("data").join("base.dat"), "written in play").fixture("the game writes a data table");
    assert_eq!(fs::read_to_string(root.join("data").join("base.dat")).fixture("read base"), "base", "the install is untouched");
    fs::write(env.join("data").join("base.dat"), "base").fixture("put it back for the verify");
    let verify = verify_environment(&root, "p").fixture("verify");
    assert!(verify.ok, "{verify:?}");
    assert_eq!(verify.recipe_sha256, report.recipe_sha256);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn copy_mode_isolates_writes_from_the_base()
{
    // `--copy` is the full write barrier: nothing is shared with the install.
    let root = fixture();
    let base = root.join("models").join("bar.img");
    let original = fs::read(&base).fixture("read base");
    let report = build_environment_with_options(
        &root,
        "p",
        CowBuildOptions {
            hardlink: false,
            hash_links: false,
            clone: false,
            force: ForceMode::Unforced,
        },
    )
    .fixture("build");
    assert_eq!(report.stats.base.linked, 0, "copy mode leaves no hardlinks");
    let status = environment_status(&root, "p").fixture("status");
    assert!(status.write_isolated);
    let environment_file = environment_root(&root, "p")
        .join("models")
        .join("bar.img");
    assert!(environment_file.is_file());
    // Writing through the environment must not reach the base file.
    fs::write(&environment_file, vec![SAMPLE_NINE_BYTE; SAMPLE_PAGE_BYTES]).fixture("write through environment");
    assert_eq!(fs::read(&base).fixture("read base"), original);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn hash_links_records_and_verifies_hardlinked_base_files()
{
    let root = fixture();
    let report = build_environment_with_options(
        &root,
        "p",
        CowBuildOptions {
            hardlink: true,
            hash_links: true,
            clone: false,
            force: ForceMode::Unforced,
        },
    )
    .fixture("build");
    assert!(report.stats.base.linked >= 1);
    let manifest = read_manifest(&root, "p")
        .fixture("manifest")
        .fixture("written manifest");
    let linked = manifest
        .base
        .iter()
        .find(|entry| entry.path.ends_with("bar.img"))
        .fixture("linked image");
    assert_eq!(linked.kind, CowEntryKind::Link);
    assert!(
        linked.sha256.is_some(),
        "--hash-links records a hash for hardlinked files"
    );
    assert!(verify_environment(&root, "p").fixture("verify").ok);
    // An in-place write through the environment reaches the shared inode.
    fs::write(
        environment_root(&root, "p").join("models").join("bar.img"),
        vec![SAMPLE_NINE_BYTE; SAMPLE_PAGE_BYTES],
    )
    .fixture("tamper link");
    let verify = verify_environment(&root, "p").fixture("verify");
    assert!(!verify.ok);
    assert!(verify.changed.iter().any(|path| path.ends_with("bar.img")));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn disk_space_shortfall_reserves_room_and_reports_both_sides()
{
    assert!(disk_space_shortfall(0, SAMPLE_DISK_SHORTFALL_INPUT).is_none());
    let (needed, available) = disk_space_shortfall(0, SAMPLE_DISK_AVAILABLE)
        .expect("the reserve alone can fail");
    assert_eq!(needed, SAMPLE_DISK_NEEDED);
    assert_eq!(available, SAMPLE_DISK_AVAILABLE);
    assert!(
        disk_space_shortfall(u64::MAX, 0).is_some(),
        "saturating arithmetic does not wrap to a false pass"
    );
    assert!(free_space_bytes(&env::temp_dir()).is_some());
}

#[test]
fn a_mods_large_assets_are_linked_to_the_library_and_its_small_files_copied()
{
    // Every mod file was copied from the library into each environment: one
    // San Andreas profile's texture packs made 13.9 GB of second copies.
    let root = fixture();
    let payload = state_directory(&root).join("library").join("m").join("source").join("payload");
    fs::write(payload.join("textures.img"), vec![SAMPLE_SEVEN_BYTE; SAMPLE_PAGE_BYTES]).fixture("a mod's texture archive");
    let report = build_environment_with_options(
        &root,
        "p",
        CowBuildOptions {
            hardlink: true,
            hash_links: false,
            clone: false,
            force: ForceMode::Unforced,
        },
    )
    .fixture("build");
    let env = environment_root(&root, "p");

    assert!(link_count(&env.join("data").join("textures.img")).is_some_and(|links| links > 1), "the archive is the library's file");
    assert_eq!(link_count(&env.join("data").join("mod.dat")), Some(1), "a data table is a copy");
    assert!(report.stats.overlay_files >= SAMPLE_OVERLAY_COUNT);
    assert!(verify_environment(&root, "p").fixture("verify").ok);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_linked_file_verifies_however_many_other_links_come_and_go()
{
    // Rebuilding environments in turn left the previous one in the trash,
    // linking the same game files; deleting it lowered every file's link
    // count below the one recorded, every linked file read as changed, and no
    // launch of the environment verified.
    let root = fixture();
    let base = root.join("models").join("bar.img");
    let other_environment = root.join("other-link.img");
    fs::hard_link(&base, &other_environment).fixture("another environment links the asset");
    build_environment_with_options(
        &root,
        "p",
        CowBuildOptions {
            hardlink: true,
            hash_links: false,
            clone: false,
            force: ForceMode::Unforced,
        },
    )
    .fixture("build");
    fs::remove_file(&other_environment).fixture("the other environment is deleted");

    assert!(verify_environment(&root, "p").fixture("verify").ok, "still shared, still valid");

    let linked = environment_root(&root, "p").join("models").join("bar.img");
    let content = fs::read(&linked).fixture("read");
    fs::remove_file(&linked).fixture("break the link");
    fs::write(&linked, content).fixture("replace it with a copy");
    let broken = verify_environment(&root, "p").fixture("verify");
    assert!(!broken.ok && broken.changed.iter().any(|path| path.ends_with("bar.img")), "a broken link is caught: {broken:?}");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
