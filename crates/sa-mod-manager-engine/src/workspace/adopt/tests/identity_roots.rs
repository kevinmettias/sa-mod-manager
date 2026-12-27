//! A matched live folder becomes a per-profile identity root without touching the mod's own config.

use super::*;

#[test]
fn a_matched_live_folder_becomes_a_profile_identity_root()
{
    let game_root = env::temp_dir().join(format!(
        "sa-mod-manager-adopt-identity-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&game_root).fixture("create fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let live = game_root.join("modloader").join("Weapons Pack");
    fs::create_dir_all(&live).fixture("create fixture");
    fs::write(live.join("file.dff"), b"x").fixture("write fixture");
    let weapons_dir = game_root
        .join(".sa-mod-manager")
        .join("mods")
        .join("weapons_pack");
    fs::create_dir_all(&weapons_dir).fixture("create fixture");
    fs::write(
        weapons_dir.join("mod.json"),
        r#"{"version":1,"id":"weapons_pack","package":"weapons_pack","install_roots":[{"source":"To the GTA root folder","target":".","kind":"direct"}]}"#,
    )
    .fixture("write fixture");

    let result = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting).fixture("apply adopt");
    assert_eq!(result.matched, 1);
    assert_eq!(result.identity_roots, 1);
    let profile = read_profile_json(
        &game_root
            .join(".sa-mod-manager")
            .join("profiles")
            .join("adopted.json"),
    )
    .fixture("read adopted profile");
    let entry = profile
        .mods
        .iter()
        .find(|entry| entry.id == "weapons_pack")
        .fixture("matched mod is in the profile");
    let root_override = entry
        .root_overrides
        .get("To the GTA root folder")
        .fixture("the root is overridden");
    assert_eq!(
        root_override.target.as_deref(),
        Some("modloader/Weapons Pack")
    );
    // The mod's own config is untouched: the override is per profile.
    let config = read_mod_config_json(&weapons_dir.join("mod.json"))
        .fixture("read mod config");
    assert_eq!(config.install_roots.first().expect("an install root").target, ".");

    let again = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::Merge).fixture("merge again");
    assert_eq!(again.identity_roots, 0, "re-applying is idempotent");
    assert_eq!(again.skipped_existing, 1);
    fs::remove_dir_all(&game_root).fixture("remove fixture");
}
