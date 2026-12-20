//! Creating an adopted profile, refusing to reuse it without merge, and idempotent merges.

use super::*;

#[test]
fn apply_creates_a_profile_without_copying_files()
{
    let game_root = env::temp_dir().join(format!(
        "sa-mod-manager-adopt-apply-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&game_root).fixture("create fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    for folder in apply_creates_a_profile_without_copying_files_cases()
    {
        fs::create_dir_all(game_root.join("modloader").join(folder))
            .fixture("create fixture");
        fs::write(
            game_root.join("modloader").join(folder).join("file.dff"),
            b"x",
        )
        .fixture("write fixture");
    }
    let known_dir = game_root
        .join(".sa-mod-manager")
        .join("mods")
        .join("known");
    fs::create_dir_all(&known_dir).fixture("create fixture");
    fs::write(
        known_dir.join("mod.json"),
        r#"{"version":1,"id":"known","package":"known","install_roots":[{"source":".","target":"modloader/KnownMod","kind":"modloader"}]}"#,
    )
    .fixture("write fixture");

    let result = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting).fixture("apply adopt");
    assert_eq!(result.matched, 1);
    assert_eq!(result.local, 1);
    let profile = read_profile_json(
        &game_root
            .join(".sa-mod-manager")
            .join("profiles")
            .join("adopted.json"),
    )
    .fixture("read adopted profile");
    assert_eq!(profile.mods.len(), SAMPLE_TWO);
    assert!(!game_root.join(".sa-mod-manager").join("library").exists());
    assert!(game_root
        .join(".sa-mod-manager")
        .join("local-packages")
        .join("local_unknownmod")
        .join("manifest.json")
        .is_file());

    // An existing profile is only reused with merge, and merge is idempotent.
    let refused = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting)
        .expect_err("existing profile is refused without merge");
    assert!(refused.to_string().contains("--merge"));

    fs::create_dir_all(game_root.join("modloader").join("LaterMod"))
        .fixture("create fixture");
    fs::write(
        game_root
            .join("modloader")
            .join("LaterMod")
            .join("file.dff"),
        b"x",
    )
    .fixture("write fixture");
    let merged = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::Merge).fixture("merge");
    assert_eq!(merged.skipped_existing, SAMPLE_TWO);
    assert_eq!(merged.local, 1);
    let profile = read_profile_json(
        &game_root
            .join(".sa-mod-manager")
            .join("profiles")
            .join("adopted.json"),
    )
    .fixture("read merged profile");
    assert_eq!(profile.mods.len(), SAMPLE_THREE);

    let again = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::Merge).fixture("merge again");
    assert_eq!(again.local, 0);
    assert_eq!(again.matched, 0);
    assert_eq!(again.skipped_existing, SAMPLE_THREE);
    fs::remove_dir_all(&game_root).fixture("remove fixture");
}

/// Cases for `apply_creates_a_profile_without_copying_files`, declared apart from the logic that reads them.
fn apply_creates_a_profile_without_copying_files_cases() -> Vec<&'static str>
{
    return vec!["KnownMod", "UnknownMod"];
}
