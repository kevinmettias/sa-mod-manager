//! Tests of pending-run records, the watcher, stale and stacked cleanup and the session's run lock.

use crate::prelude::FixtureValue;
use super::super::launch::{forget_pending_run, load_pending_run_records, is_pending_run_match_for_current_session, remember_pending_run};
use crate::prelude::*;
use crate::ui::san_andreas_mod_ui::{PendingRunRecord, PendingRunStatus};
use crate::ui::san_andreas_mod_ui::SanAndreasModUi;
use super::*;

#[cfg(test)]
const TEST_PID: u32 = 1234;
#[cfg(test)]
const TEST_PENDING_PID: u32 = 42;
#[cfg(test)]
const OTHER_TEST_PID: u32 = 99;

/// Fixture values: the UI state under judgment is what these name.
pub(super) const STALE_WATCH_SECS: u64 = 3;

#[test]
fn pending_run_records_survive_reload_and_can_be_forgotten()
{
    let game_root = test_root("pending_run_records");
    let journal = game_root
        .join(".sa-mod-manager")
        .join("journals")
        .join("run-default-123.journal");
    fs::create_dir_all(journal.parent().fixture("the test fixture is created before this assertion reads it")).fixture("the test fixture is created before this assertion reads it");
    let materialized = game_root.join("CLEO").join("gravityfix.cs");
    fs::create_dir_all(materialized.parent().fixture("the test fixture is created before this assertion reads it")).fixture("the test fixture is created before this assertion reads it");
    fs::write(&materialized, "script").fixture("the test fixture is created before this assertion reads it");
    fs::write(
        &journal,
        format!(
            "version=1\nmode=ephemeral-run\nnew={}\n",
            escape_value(&materialized.display().to_string())
        ),
    )
    .fixture("the test fixture is created before this assertion reads it");

    remember_pending_run(&game_root, &journal, Some(TEST_PID)).fixture("the test fixture is created before this assertion reads it");
    let records = load_pending_run_records(&game_root).fixture("the test fixture is created before this assertion reads it");

    assert_eq!(records.len(), 1);
    let record = records.first().fixture("the remembered run");
    assert_eq!(record.journal, journal);
    assert_eq!(record.pid, Some(TEST_PID));

    forget_pending_run(&game_root, &journal).fixture("the test fixture is created before this assertion reads it");
    assert!(load_pending_run_records(&game_root).fixture("the test fixture is created before this assertion reads it").is_empty());
    remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn stale_pending_runs_are_bulk_cleaned_after_validation()
{
    let game_root = test_root("stale_pending_cleanup");
    let journal = game_root
        .join(".sa-mod-manager")
        .join("journals")
        .join("run-default-456.journal");
    let materialized = game_root.join("modloader").join("test").join("file.txt");
    fs::create_dir_all(journal.parent().fixture("the test fixture is created before this assertion reads it")).fixture("the test fixture is created before this assertion reads it");
    fs::create_dir_all(materialized.parent().fixture("the test fixture is created before this assertion reads it")).fixture("the test fixture is created before this assertion reads it");
    fs::write(&materialized, "payload").fixture("the test fixture is created before this assertion reads it");
    fs::write(
        &journal,
        format!(
            "version=1\nmode=ephemeral-run\nnew={}\n",
            escape_value(&materialized.display().to_string())
        ),
    )
    .fixture("the test fixture is created before this assertion reads it");
    remember_pending_run(&game_root, &journal, Some(u32::MAX)).fixture("the test fixture is created before this assertion reads it");

    let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());
    assert_eq!(ui.pending_runs.len(), 1);
    assert_eq!(ui.pending_runs.first().fixture("the stale run").status, PendingRunStatus::Stale);

    ui.cleanup_stale_pending_runs();

    assert!(!materialized.exists());
    assert!(load_pending_run_records(&game_root).fixture("the test fixture is created before this assertion reads it").is_empty());
    remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn pending_run_watcher_auto_cleans_finished_pid_backed_runs()
{
    let game_root = test_root("pending_run_watcher_cleanup");
    let journal = game_root
        .join(".sa-mod-manager")
        .join("journals")
        .join("run-default-789.journal");
    let materialized = game_root.join("CLEO").join("watcher.cs");
    fs::create_dir_all(journal.parent().fixture("the test fixture is created before this assertion reads it")).fixture("the test fixture is created before this assertion reads it");
    fs::create_dir_all(materialized.parent().fixture("the test fixture is created before this assertion reads it")).fixture("the test fixture is created before this assertion reads it");
    fs::write(&materialized, "script").fixture("the test fixture is created before this assertion reads it");
    fs::write(
        &journal,
        format!(
            "version=1\nmode=ephemeral-run\nnew={}\n",
            escape_value(&materialized.display().to_string())
        ),
    )
    .fixture("the test fixture is created before this assertion reads it");
    remember_pending_run(&game_root, &journal, Some(u32::MAX)).fixture("the test fixture is created before this assertion reads it");

    let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());
    ui.last_pending_watch = Instant::now() - Duration::from_secs(STALE_WATCH_SECS);
    ui.tick_pending_run_watcher();

    assert!(!materialized.exists());
    assert!(load_pending_run_records(&game_root).fixture("the test fixture is created before this assertion reads it").is_empty());
    assert!(ui.status.contains("auto-cleaned 1"));
    remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn the_pending_run_watcher_waits_for_a_run_another_process_holds()
{
    // The watcher rolled stale runs back without the run lock, so it could
    // undo files while a CLI run (holding the lock) was materializing or
    // its game was running over identical content.
    let game_root = test_root("pending_run_watcher_lock");
    let StaleUiRun { journal: _journal, materialized } = stale_ui_run(&game_root, "run-default-790.journal");
    let other_process = acquire_run_lock(&game_root).fixture("another run holds the lock");

    let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());
    ui.last_pending_watch = Instant::now() - Duration::from_secs(STALE_WATCH_SECS);
    ui.tick_pending_run_watcher();

    assert!(materialized.exists(), "nothing is rolled back under another run's lock");
    assert_eq!(load_pending_run_records(&game_root).fixture("records").len(), 1);
    drop(other_process);
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}

#[test]
fn a_later_successful_cleanup_releases_the_sessions_run_lock()
{
    // The session holds the run lock for its game. When cleanup at game
    // exit failed and a later retry (the watcher, or Clean) succeeded, the
    // lock was never released: every later Play, import or CLI command
    // failed with "another run is already in progress" until restart.
    let game_root = test_root("pending_run_lock_release");
    let StaleUiRun { journal, materialized } = stale_ui_run(&game_root, "run-default-791.journal");
    let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());
    ui.pending_journal = Some(journal.clone());
    ui.active_run = Some(crate::ui::san_andreas_mod_ui::ActiveRun {
        journal: journal.clone(),
        txid: "run-default-791".to_string(),
        profile: "default".to_string(),
        launch_args: Vec::new(),
        started_unix: 0,
        _run_lock: Some(acquire_run_lock(&game_root).fixture("the session's lock")),
    });

    ui.last_pending_watch = Instant::now() - Duration::from_secs(STALE_WATCH_SECS);
    ui.tick_pending_run_watcher();

    assert!(!materialized.exists(), "the retry cleaned the run");
    assert!(ui.active_run.is_none(), "the session's run is over");
    drop(acquire_run_lock(&game_root).fixture("the run lock is free again"));
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}

#[test]
fn launch_guard_allows_only_current_session_running_pending_record()
{
    let current = PendingRunRecord {
        journal: PathBuf::from("current.journal"),
        pid: Some(TEST_PENDING_PID),
        status: PendingRunStatus::Running,
        detail: String::new(),
    };
    let external = PendingRunRecord {
        journal: PathBuf::from("external.journal"),
        pid: Some(OTHER_TEST_PID),
        status: PendingRunStatus::Running,
        detail: String::new(),
    };
    let stale = PendingRunRecord {
        journal: PathBuf::from("stale.journal"),
        pid: Some(TEST_PENDING_PID),
        status: PendingRunStatus::Stale,
        detail: String::new(),
    };

    assert!(is_pending_run_match_for_current_session(
        &current,
        Some(TEST_PENDING_PID)
    ));
    assert!(!is_pending_run_match_for_current_session(
        &external,
        Some(TEST_PENDING_PID)
    ));
    assert!(!is_pending_run_match_for_current_session(
        &stale,
        Some(TEST_PENDING_PID)
    ));
    assert!(!is_pending_run_match_for_current_session(&current, None));
}

#[test]
fn zero_pid_is_not_running()
{
    assert!(!crate::game_launch::is_program_running_as(0, None));
}

#[cfg(windows)]
#[test]
fn a_pending_run_whose_process_id_was_reused_can_be_cleaned_up()
{
    // Windows gives a closed program's id to a program it starts later, so
    // once the game closed (or the machine restarted under it) the id a
    // pending run recorded can name an unrelated program. Judged by the id
    // alone, that program kept the run "running": its cleanup was blocked
    // until the unrelated program exited, and the game folder stayed modded.
    let game_root = test_root("pending_run_reused_pid");
    let journal = game_root
        .join(".sa-mod-manager")
        .join("journals")
        .join("run-default-reused.journal");
    let materialized = game_root.join("CLEO").join("reused.cs");
    fs::create_dir_all(journal.parent().fixture("journal folder")).fixture("create the journal folder");
    fs::create_dir_all(materialized.parent().fixture("CLEO folder")).fixture("create the CLEO folder");
    fs::write(&materialized, "script").fixture("write the run's file");
    fs::write(
        &journal,
        format!(
            "version=1\nmode=ephemeral-run\nnew={}\n",
            escape_value(&materialized.display().to_string())
        ),
    )
    .fixture("write the run journal");
    let mut game = spawn_waiting_program();
    let game_pid = game.id();
    remember_pending_run(&game_root, &journal, Some(game_pid)).fixture("remember the run");
    game.kill().fixture("close the game");
    game.wait().fixture("the game closed");
    drop(game);
    // The game's id now names another program.
    let mut unrelated = spawn_waiting_program();
    let record_path = super::super::pending_record_path(&game_root, &journal);
    let record = fs::read_to_string(&record_path)
        .fixture("read the pending record")
        .replace(&format!("pid={game_pid}\n"), &format!("pid={}\n", unrelated.id()));
    fs::write(&record_path, record).fixture("the record names the reused id");

    let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());
    let pending = ui.pending_runs.first().fixture("the pending run").clone();
    let status = pending.status;
    let detail = pending.detail.clone();
    ui.cleanup_pending_run_record(pending);
    let cleaned = !materialized.exists();
    let ui_status = ui.status.clone();

    let _ = unrelated.kill();
    let _ = unrelated.wait();
    remove_directory_if_exists(&game_root).fixture("remove the fixture");
    assert_eq!(status, PendingRunStatus::Stale, "{detail}");
    assert!(cleaned, "the run is cleaned up: {ui_status}");
}

#[cfg(windows)]
pub(super) fn spawn_waiting_program() -> std::process::Child
{
    return std::process::Command::new("ping")
        .args(["-n", "30", "127.0.0.1"])
        .stdout(std::process::Stdio::null())
        .spawn()
        .fixture("start a program that waits");
}

#[test]
fn stacked_finished_runs_are_cleaned_up_newest_first()
{
    // Finished runs were cleaned up in journal-name order, the oldest
    // first. The earlier run's script had been replaced by the later run,
    // so its cleanup refused, the loop stopped, and the game folder stayed
    // modded on every pass.
    for bulk in stacked_finished_runs_are_cleaned_up_newest_first_cases()
    {
        let StackedRuns { root, deployed } =
            stacked_finished_runs(if bulk { "ui_stacked_bulk" } else { "ui_stacked_auto" });
        let game_root = root.join("game");
        let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());

        if bulk
        {
            ui.cleanup_stale_pending_runs();
        }
        else
        {
            ui.cleanup_finished_pending_runs();
        }

        assert!(!deployed.exists(), "both runs are undone: {}", ui.status);
        assert!(load_pending_run_records(&game_root).fixture("records").is_empty(), "{}", ui.status);
        remove_directory_if_exists(&root).fixture("remove fixture");
    }
}

/// Cases for `stacked_finished_runs_are_cleaned_up_newest_first`, declared apart from the logic that reads them.
pub(super) fn stacked_finished_runs_are_cleaned_up_newest_first_cases() -> Vec<bool>
{
    return vec![false, true];
}

/// Two finished runs stacked in the game folder: the later one replaced the
/// earlier one's script, and both wait in the pending-run list.
pub(super) struct StackedRuns
{
    pub(super) root: PathBuf,
    pub(super) deployed: PathBuf,
}

pub(super) fn stacked_finished_runs(name: &str) -> StackedRuns
{
    let root = test_root(name);
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).fixture("game");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("exe");
    let package = root.join("Pack");
    let script = package.join("CLEO").join("pack.cs");
    fs::create_dir_all(script.parent().fixture("CLEO")).fixture("create CLEO");
    let options = CommandOptions {
        game_root: game_root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let import = || {
        crate::workspace::import_package_with_options(
            &package,
            &options,
            crate::workspace::OptionSelection::DeclaredOnly,
            crate::workspace::RootRefresh::Keep,
        )
        .fixture("import");
    };
    fs::write(&script, b"one").fixture("version one");
    import();
    let config = state_directory(&game_root).join("mods").join(package_id(&package)).join("mod.json");
    crate::workspace::add_mod_to_profile_json(&game_root, "default", &config).fixture("add to profile");
    let first = crate::planning::prepare_run(&game_root, "default", crate::planning::PrepareRunOptions::default())
        .fixture("the first run");
    // Journals are named by the second they start in; the later run's
    // name then sorts after the earlier one's.
    // literal: allow: the fixture value is the specimen under judgment
    std::thread::sleep(Duration::from_millis(1100)); // flakiness: allow: the sleep covers the launch handoff grace so cleanup can observe the game exit it then asserts
    fs::write(&script, b"two").fixture("version two");
    import();
    // literal: allow: the fixture value is the specimen under judgment
    let second = crate::planning::prepare_run(&game_root, "default", crate::planning::PrepareRunOptions::default())
        .fixture("the second run, stacked on the first");
    let deployed = game_root.join("CLEO").join("pack.cs");
    assert_eq!(fs::read_to_string(&deployed).fixture("deployed"), "two");
    for journal in [&first.journal, &second.journal]
    {
        remember_pending_run(&game_root, Path::new(journal), Some(u32::MAX)).fixture("remember the run");
    }
    return StackedRuns { root, deployed };
}
