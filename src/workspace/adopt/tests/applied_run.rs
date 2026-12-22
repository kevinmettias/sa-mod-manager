//! Adoption refuses while a run's files are still deployed in the game folder.

use super::*;

#[test]
fn nothing_is_adopted_while_a_run_is_still_applied()
{
    // Adopt registers what it finds in the game folder as the user's own
    // installed mods. A run not cleaned up yet has its files there too
    // (GTA IV plugins and scripts are adopted file by file), so they were
    // adopted as live mods, and the run's cleanup then deleted them from
    // under their new configs.
    let game_root = env::temp_dir().join(format!(
        "sa-mod-manager-adopt-applied-run-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(game_root.join("plugins")).fixture("create plugins");
    fs::write(game_root.join("GTAIV.exe"), b"exe").fixture("write exe");
    fs::write(game_root.join("plugins").join("Deployed.asi"), b"asi").fixture("a run's file");
    ensure_state(&game_root).fixture("state");
    let journal = state_directory(&game_root).join("journals").join("run-default-1.journal");
    fs::create_dir_all(journal.parent().fixture("journals")).fixture("create journals");
    fs::write(&journal, "version=1\nmode=ephemeral-run\n").fixture("write journal");
    crate::planning::record_deploy_event(&game_root, crate::model::DeployEventKind::Prepared, "default", &journal).fixture("record prepare");

    let refused = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting);

    assert!(refused.is_err(), "nothing is adopted over an applied run");
    assert!(
        !state_directory(&game_root).join("profiles").join("adopted.json").exists(),
        "no profile was written"
    );
    crate::planning::record_deploy_event(&game_root, crate::model::DeployEventKind::RolledBack, "", &journal).fixture("record cleanup");
    apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting)
        .fixture("adopt once the run is cleaned up");
    fs::remove_dir_all(&game_root).fixture("remove fixture");
}
