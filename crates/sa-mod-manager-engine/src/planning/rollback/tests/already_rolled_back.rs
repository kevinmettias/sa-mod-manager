//! Tests that cleaning up a journal already rolled back records the run as rolled back.

use crate::prelude::FixtureValue;
use super::super::rollback_journal;
use super::*;

#[test]
fn cleaning_up_a_run_already_rolled_back_records_it_as_rolled_back()
{
    // A cleanup marks its journal rolled back and then records the
    // rollback in the deploy history. When that record could not be
    // written (it is only warned about) or the process ended between the
    // two, the history said the run was still applied: installs, adopt,
    // baselines and state restores refused with "clean it up with
    // `cleanup-run`", and `cleanup-run` returned at once on the marked
    // journal, so nothing could ever clear it.
    let game_root = test_root("rollback_records_marked_journal");
    let journal = game_root.join(".sa-mod-manager").join("journals").join("run-p-7.journal");
    write_journal(&journal, &["rolled_back=7".to_string()]);
    crate::planning::record_deploy_event(&game_root, crate::model::DeployEventKind::Prepared, "p", &journal)
        .fixture("the run was recorded as prepared");
    assert_eq!(
        crate::planning::deploy_history::applied_runs(&game_root),
        vec!["run-p-7".to_string()],
        "the history still holds the run as applied"
    );

    rollback_journal(&journal, &game_root).fixture("clean up again");

    assert!(
        crate::planning::deploy_history::applied_runs(&game_root).is_empty(),
        "the run is no longer applied"
    );
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}
