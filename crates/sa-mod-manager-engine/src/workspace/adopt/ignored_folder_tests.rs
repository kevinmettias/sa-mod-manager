//! Folders switched off in `modloader.ini` (ignored, or priority 0) are adopted switched off.

use super::*;

#[test]
fn a_folder_modloader_skips_is_adopted_switched_off()
{
    // Adopt mirrors the installed game, but entered every ModLoader folder
    // as enabled, also those the user had switched off in ModLoader: an
    // IgnoreMods entry (in the active profile or one it inherits) or a
    // priority of 0. The adopted profile then counted mods the game never
    // loaded as providers, and preflight told the user to undo ignores
    // they had set on purpose.
    let game_root = env::temp_dir().join(format!(
        "sa-mod-manager-adopt-ignored-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&game_root).fixture("create fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    for folder in ["Cars", "Old Skins", "Zeroed"]
    {
        fs::create_dir_all(game_root.join("modloader").join(folder)).fixture("create fixture");
        fs::write(game_root.join("modloader").join(folder).join("file.dff"), b"x").fixture("write fixture");
    }
    fs::write(
        game_root.join("modloader").join("modloader.ini"),
        "[Folder.Config]\r\nProfile = Mine\r\n\r\n[Profiles.Mine.Config]\r\nParents = Base\r\n\r\n[Profiles.Mine.Priority]\r\nZeroed = 0\r\n\r\n[Profiles.Base.IgnoreMods]\r\nold*\r\n",
    )
    .fixture("write fixture");

    apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting)
        .fixture("apply adopt");

    let profile = read_profile_json(
        &game_root.join(".sa-mod-manager").join("profiles").join("adopted.json"),
    )
    .fixture("read adopted profile");
    let enabled = |id: &str| {
        return profile
            .mods
            .iter()
            .find(|entry| entry.id == id)
            .map(|entry| entry.enabled)
            .fixture("the folder is adopted");
    };
    assert!(enabled("local_cars"), "a folder ModLoader loads stays enabled");
    assert!(!enabled("local_old_skins"), "a folder the inherited profile ignores is off");
    assert!(!enabled("local_zeroed"), "a folder at priority 0 is off");
    fs::remove_dir_all(&game_root).fixture("remove fixture");
}
