//! Tests for which journaled runs are reported as pending cleanup.

use crate::prelude::FixtureValue;
use super::*;

pub(super) const FINISHED_UNIX: u64 = 2;

pub(super) const MANUAL_JOURNAL_AGE_SECS: u64 = 60;

#[test]
fn a_manual_edit_journal_is_not_reported_as_a_run_pending_cleanup()
{
    // Doctor's own fixes (a ModLoader prune, a priority apply) are
    // journaled edits. The newest journal of any kind was taken as the
    // last run: having no launch outcome, it was reported as a run to
    // clean up (cleaning it up undoes the fix), and it hid the real
    // failed run before it.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-doctor-manual-journal-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let journals = state.join("journals");
    fs::create_dir_all(&journals).expect("create fixture");
    let run = journals.join("run-1.journal");
    fs::write(&run, "version=1\ntxid=run-1\nprofile=p\nmode=ephemeral-run\ncreated_unix=1\n")
        .expect("write run journal");
    crate::planning::write_run_outcome(
        &state,
        &crate::planning::RunOutcome {
            version: 1,
            txid: crate::planning::txid_from_journal(&run),
            profile: "p".to_string(),
            result: crate::planning::RUN_RESULT_GAME_ERROR.to_string(),
            exit_code: Some(1),
            duration_ms: None,
            launch_args: Vec::new(),
            started_unix: 1,
            finished_unix: FINISHED_UNIX,
        },
    )
    .expect("record the failed run");
    let manual = journals.join("manual-modloader-prune-2.journal");
    fs::write(&manual, "version=1\ntxid=manual-modloader-prune-2\nmode=manual-edit\ncreated_unix=2\n")
        .expect("write manual journal");
    fs::OpenOptions::new()
        .write(true)
        .open(&manual)
        .and_then(|file| file.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(MANUAL_JOURNAL_AGE_SECS)))
        .expect("the manual edit is the newest journal");

    let mut findings = Vec::new();
    super::super::collect_run_findings(&root, &mut findings);

    let ids: Vec<&str> = findings.iter().map(|finding| finding.id.as_str()).collect();
    assert!(ids.contains(&"run.last_failed"), "the failed run is still reported: {ids:?}");
    assert!(!ids.contains(&"run.pending_cleanup"), "a manual edit is no run: {ids:?}");
    remove_fixture(&root);
}

#[test]
fn a_run_already_cleaned_up_is_not_reported_pending()
{
    // A run prepared without a launch records no launch outcome. Doctor
    // took that alone to mean the run was still in the game folder, and
    // asked for a cleanup the run had already had.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-doctor-cleaned-run-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let journals = state_directory(&root).join("journals");
    fs::create_dir_all(&journals).fixture("create journals");
    let header = "version=1\ndirs=journaled\ntxid=run-p-1\nprofile=p\nmode=ephemeral-run\ncreated_unix=1\n";
    fs::write(journals.join("run-p-1.journal"), format!("{header}rolled_back=2\n")).fixture("write a cleaned journal");

    let mut findings = Vec::new();
    collect_run_findings(&root, &mut findings);

    assert!(
        !findings.iter().any(|finding| finding.id == "run.pending_cleanup"),
        "{:?}",
        findings.iter().map(|finding| &finding.id).collect::<Vec<_>>()
    );

    fs::write(journals.join("run-p-1.journal"), header).fixture("write an applied journal");
    let mut findings = Vec::new();
    collect_run_findings(&root, &mut findings);
    assert!(findings.iter().any(|finding| finding.id == "run.pending_cleanup"), "a run still applied is reported");

    let playing = crate::planning::acquire_run_lock(&root).fixture("the run waits for its game");
    let mut findings = Vec::new();
    collect_run_findings(&root, &mut findings);
    assert!(
        !findings.iter().any(|finding| finding.id == "run.pending_cleanup"),
        "the game is still open, and its files belong there"
    );
    drop(playing);
    remove_fixture(&root);
}
