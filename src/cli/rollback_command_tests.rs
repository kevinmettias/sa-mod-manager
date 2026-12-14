//! Tests that `rollback` waits for a live run.

use super::*;
use crate::prelude::FixtureValue;

#[test]
fn rollback_waits_for_a_live_run()
{
    // A managed launch holds the run lock while the game runs, and
    // `cleanup-run` takes it. `rollback` restored a journal's files
    // without it, under the running game or between a prepare's backups
    // and its copies.
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-rollback-locked-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let journals = state_directory(&root).join("journals");
    fs::create_dir_all(&journals).fixture("create fixture");
    let added = root.join("added.txt");
    fs::write(&added, "installed").fixture("write fixture");
    let journal = journals.join("install-locked.journal");
    fs::write(&journal, format!("version=1\nnew={}\n", escape_value(&added.display().to_string())))
        .fixture("write journal");
    let arguments = vec![
        journal.display().to_string(),
        GAME_FLAG.to_string(),
        root.display().to_string(),
    ];

    let live_run = acquire_run_lock(&root).fixture("a run is live");
    let refused = handle_rollback_command(arguments.clone());
    assert!(refused.is_err(), "rollback waits for the live run");
    assert!(added.exists(), "the game folder is untouched");
    drop(live_run);

    handle_rollback_command(arguments).fixture("rollback once the run ends");
    assert!(!added.exists(), "the journal's file is taken back");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
