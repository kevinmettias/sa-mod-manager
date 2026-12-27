//! Tests that `modloader prune` waits for a live run.

use super::*;
use crate::prelude::FixtureValue;

#[test]
fn modloader_prune_waits_for_a_live_run()
{
    // A managed launch holds the run lock while the game runs, so nothing
    // else rewrites the files the run deployed. `modloader prune` rewrote
    // modloader.ini without taking it; when the game closed, the run's
    // rollback found modloader.ini changed under it, refused to restore
    // anything, and left the game folder modded.
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-modloader-prune-locked-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let ini = root.join("modloader").join("modloader.ini");
    fs::create_dir_all(&root).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    fs::create_dir_all(ini.parent().fixture("parent")).fixture("create fixture");
    fs::create_dir_all(state_directory(&root).join("profiles")).fixture("create fixture");
    let original = "[Folder.Config]\nProfile = Default\n[Profiles.SAMM_gone.Priority]\nA = 1\n";
    fs::write(&ini, original).fixture("write fixture");
    let arguments = vec![
        "prune".to_string(),
        GAME_FLAG.to_string(),
        root.display().to_string(),
    ];

    let live_run = acquire_run_lock(&root).fixture("a run is live");
    let refused = handle_folder_loader_command(arguments.clone());
    assert!(refused.is_err(), "prune waits for the live run");
    assert_eq!(fs::read_to_string(&ini).fixture("read ini"), original, "modloader.ini is untouched");
    drop(live_run);

    handle_folder_loader_command(arguments).fixture("prune once the run ends");
    assert!(!fs::read_to_string(&ini).fixture("read ini").contains("SAMM_gone"));
    fs::remove_dir_all(&root).fixture("remove fixture");
}
