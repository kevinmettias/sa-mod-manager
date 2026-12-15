//! Saints Row adoption: matching `Mods/` folders to imported mods and keeping them where they lie.

use super::*;

#[test]
fn mods_folder_matches_imported_mod_by_id()
{
    let mut known = BTreeMap::new();
    known.insert("mytexturemod".to_string(), "MyTextureMod".to_string());
    assert_eq!(
        matched_manager_mod("MyTextureMod", &known).as_deref(),
        Some("MyTextureMod")
    );
    assert!(matched_manager_mod("OtherMod", &known).is_none());
}

#[test]
fn a_matched_saints_row_mod_is_pointed_at_its_live_mods_folder()
{
    // A Saints Row candidate is `Mods/<name>`, already game-relative. The
    // identity override prefixed it with `modloader/`, so the matched mod
    // was retargeted into `modloader/Mods/MyMod`, a folder no Saints Row
    // game reads, and the next run copied the mod there.
    let game_root = saints_row_fixture("sr2-matched", "SR2_pc.exe");
    let config_dir = state_directory(&game_root).join("mods").join("mymod");
    fs::create_dir_all(&config_dir).fixture("create fixture");
    fs::write(
        config_dir.join("mod.json"),
        r#"{"version":1,"id":"mymod","package":"mymod","install_roots":[{"source":"payload","target":".","kind":"direct_managed","enabled":true,"optional":false}]}"#,
    )
    .fixture("write fixture");

    let result = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting).fixture("adopt");

    assert_eq!(result.matched, 1);
    let profile = read_profile_json(
        &state_directory(&game_root).join("profiles").join("adopted.json"),
    )
    .fixture("read profile");
    let entry = profile
        .mods
        .iter()
        .find(|entry| entry.id == "mymod")
        .fixture("the matched mod is in the profile");
    assert_eq!(
        entry
            .root_overrides
            .get("payload")
            .and_then(|root_override| root_override.target.as_deref()),
        Some("Mods/MyMod")
    );
    fs::remove_dir_all(&game_root).fixture("remove fixture");
}

#[test]
fn an_adopted_saints_row_the_third_folder_stays_where_it_lies()
{
    // SR3 and Remastered adopt the same `Mods/<name>` folders as SR2, but
    // only SR2 counted as an identity adapter, so their local packages
    // targeted `modloader/Mods/<name>` and a run copied the live folder
    // into a tree the game never reads instead of leaving it in place.
    for (label, executable) in an_adopted_saints_row_the_third_folder_stays_where_it_lies_cases()
    {
        let game_root = saints_row_fixture(label, executable);

        let result = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting).fixture("adopt");

        assert_eq!(result.local, 1, "{executable}");
        let profile = read_profile_json(
            &state_directory(&game_root).join("profiles").join("adopted.json"),
        )
        .fixture("read profile");
        let adopted = profile.mods.first().expect("the adopted mod");
        let config = read_mod_config_json(&adopted.config).fixture("read local package");
        let install_root = config.install_roots.first().expect("an install root");
        assert_eq!(install_root.target, "Mods/MyMod", "{executable}");
        assert_ne!(install_root.kind, "modloader", "{executable}");
        fs::remove_dir_all(&game_root).fixture("remove fixture");
    }
}

/// Cases for `an_adopted_saints_row_the_third_folder_stays_where_it_lies`, declared apart from the logic that reads them.
fn an_adopted_saints_row_the_third_folder_stays_where_it_lies_cases() -> Vec<(&'static str, &'static str)>
{
    return vec![("sr3", "SaintsRowTheThird.exe"), ("sr3r", "SRTTR.exe")];
}

fn saints_row_fixture(label: &str, executable: &str) -> PathBuf
{
    let game_root = env::temp_dir().join(format!(
        "sa-mod-manager-adopt-{label}-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(game_root.join("Mods").join("MyMod")).fixture("create fixture");
    fs::write(game_root.join(executable), b"exe").fixture("write fixture");
    fs::write(game_root.join("Mods").join("MyMod").join("x.xtbl"), b"x")
        .fixture("write fixture");
    ensure_state(&game_root).fixture("create state");
    return game_root;
}
