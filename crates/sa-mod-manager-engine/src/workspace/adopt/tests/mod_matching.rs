//! Which manager mod a `modloader/` folder claims by name, and a mod owning several folders entering the profile once.

use super::*;

#[test]
fn a_folder_name_never_claims_another_mods_identity()
{
    // `SkyGfx_Extra` is not the skygfx mod, and `Car` is not
    // cartoon_shader, but a bare prefix matched both: a fresh adopt wrote
    // skygfx into the profile twice, and a merge retargeted the profile's
    // skygfx at `modloader/SkyGfx_HD`, so the next run copied skygfx over
    // an unrelated mod's files.
    let game_root = env::temp_dir().join(format!(
        "sa-mod-manager-adopt-loose-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&game_root).fixture("create fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    for folder in a_folder_name_never_claims_another_mods_identity_cases()
    {
        fs::create_dir_all(game_root.join("modloader").join(folder)).fixture("create fixture");
        fs::write(game_root.join("modloader").join(folder).join("file.dff"), b"x")
            .fixture("write fixture");
    }
    for (id, target) in a_folder_name_never_claims_another_mods_identity_cases_2()
    {
        let config_dir = state_directory(&game_root).join("mods").join(id);
        fs::create_dir_all(&config_dir).fixture("create fixture");
        fs::write(
            config_dir.join("mod.json"),
            format!(
                r#"{{"version":1,"id":"{id}","package":"{id}","install_roots":[{{"source":".","target":"{target}","kind":"modloader","enabled":true,"optional":false}}]}}"#
            ),
        )
        .fixture("write fixture");
    }
    let profile_path = state_directory(&game_root).join("profiles").join("adopted.json");

    let result = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting).fixture("adopt");

    assert_eq!(result.matched, 1);
    assert_eq!(result.local, SAMPLE_TWO);
    let profile = read_profile_json(&profile_path).fixture("read profile");
    let mut ids: Vec<&str> = profile.mods.iter().map(|entry| entry.id.as_str()).collect();
    ids.sort_unstable();
    assert_eq!(ids, vec!["local_car", "local_skygfx_extra", "skygfx"]);

    fs::create_dir_all(game_root.join("modloader").join("SkyGfx_HD")).fixture("create fixture");
    fs::write(game_root.join("modloader").join("SkyGfx_HD").join("file.dff"), b"x")
        .fixture("write fixture");
    let merged = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::Merge).fixture("merge");

    assert_eq!(merged.local, 1);
    let profile = read_profile_json(&profile_path).fixture("read profile");
    let skygfx = profile
        .mods
        .iter()
        .find(|entry| entry.id == "skygfx")
        .fixture("skygfx stays in the profile");
    assert!(skygfx.root_overrides.is_empty(), "{:?}", skygfx.root_overrides);
    fs::remove_dir_all(&game_root).fixture("remove fixture");
}

/// Cases for `a_folder_name_never_claims_another_mods_identity`, declared apart from the logic that reads them.
fn a_folder_name_never_claims_another_mods_identity_cases() -> Vec<&'static str>
{
    return vec!["SkyGfx", "SkyGfx_Extra", "Car"];
}

/// Cases for `a_folder_name_never_claims_another_mods_identity`, declared apart from the logic that reads them.
fn a_folder_name_never_claims_another_mods_identity_cases_2() -> Vec<(&'static str, &'static str)>
{
    return vec![("skygfx", "modloader/SkyGfx"), ("cartoon_shader", ".")];
}

#[test]
fn a_mod_owning_two_live_folders_is_adopted_once()
{
    // Both folders are the pack's own targets, so each matched it, and the
    // profile received the pack twice: one run deployed it twice over and
    // enabling or disabling it reached only the first entry.
    let game_root = env::temp_dir().join(format!(
        "sa-mod-manager-adopt-two-folders-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&game_root).fixture("create fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    for folder in a_mod_owning_two_live_folders_is_adopted_once_cases()
    {
        fs::create_dir_all(game_root.join("modloader").join(folder)).fixture("create fixture");
        fs::write(game_root.join("modloader").join(folder).join("file.dff"), b"x")
            .fixture("write fixture");
    }
    let config_dir = state_directory(&game_root).join("mods").join("pack");
    fs::create_dir_all(&config_dir).fixture("create fixture");
    fs::write(
        config_dir.join("mod.json"),
        r#"{"version":1,"id":"pack","package":"pack","install_roots":[{"source":"cars","target":"modloader/PackCars","kind":"modloader","enabled":true,"optional":false},{"source":"skins","target":"modloader/PackSkins","kind":"modloader","enabled":true,"optional":false}]}"#,
    )
    .fixture("write fixture");

    apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting).fixture("adopt");

    let profile = read_profile_json(
        &state_directory(&game_root).join("profiles").join("adopted.json"),
    )
    .fixture("read profile");
    let ids: Vec<&str> = profile.mods.iter().map(|entry| entry.id.as_str()).collect();
    assert_eq!(ids, vec!["pack"]);
    fs::remove_dir_all(&game_root).fixture("remove fixture");
}

/// Cases for `a_mod_owning_two_live_folders_is_adopted_once`, declared apart from the logic that reads them.
fn a_mod_owning_two_live_folders_is_adopted_once_cases() -> Vec<&'static str>
{
    return vec!["PackCars", "PackSkins"];
}
