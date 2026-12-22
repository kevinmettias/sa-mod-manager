//! GTA IV adoption targets the live `plugins/` and `scripts/` folders, never a `modloader/` path.

use super::*;

#[test]
fn gta_iv_adopt_targets_live_folders_without_a_modloader_path()
{
    let game_root = env::temp_dir().join(format!(
        "sa-mod-manager-adopt-iv-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&game_root).fixture("the test fixture is created before this assertion reads it");
    fs::write(game_root.join("GTAIV.exe"), b"exe")
        .fixture("the test fixture is created before this assertion reads it");
    fs::create_dir_all(game_root.join("plugins")).fixture("the test fixture is created before this assertion reads it");
    fs::write(game_root.join("plugins").join("Mod.asi"), b"asi")
        .fixture("the test fixture is created before this assertion reads it");
    fs::create_dir_all(game_root.join("scripts")).fixture("the test fixture is created before this assertion reads it");
    fs::write(game_root.join("scripts").join("My.net.dll"), b"dll")
        .fixture("the test fixture is created before this assertion reads it");
    ensure_state(&game_root).fixture("the test fixture is created before this assertion reads it");

    apply_adopt(&game_root, "adopted-iv", Activation::LeaveInactive, ProfileMerge::RefuseExisting).fixture("adopt applies");

    let profile = read_profile_json(
        &state_directory(&game_root)
            .join("profiles")
            .join("adopted-iv.json"),
    )
    .fixture("profile was written");
    let mut targets: Vec<String> = Vec::new();
    for entry in &profile.mods
    {
        let config = read_mod_config_json(&entry.config).fixture("mod config was written");
        assert_eq!(config.shape, Some(crate::model::PackageShape::Mixed));
        for root in &config.install_roots
        {
            // GTA IV has no modloader folder; adopted roots point at the
            // live plugins/, scripts/ (or update/) folders.
            assert_ne!(root.kind, "modloader");
            targets.push(root.target.clone());
        }
    }
    targets.sort();
    assert_eq!(targets, vec!["plugins".to_string(), "scripts".to_string()]);
    fs::remove_dir_all(&game_root).fixture("the test fixture is created before this assertion reads it");
}
