use crate::prelude::FixtureValue;
use super::{export_telemetry_summary, load_telemetry_summary};
use crate::prelude::*;

/// Fixture values: the UI summary under judgment is what these name.
const SAMPLE_EVENT_COUNT: usize = 2;
const SAMPLE_COPIED_FILES: usize = 1;



#[test]
fn the_window_comes_forward_unless_it_opens_beside_a_game_that_is_starting()
{
    use crate::window::{MapOpening, UiOpener, is_beside_a_starting_game};
    let map = MapOpening::default();
    let launched = UiOpener::SteamPrompt { launcher: Some(42) };
    assert!(is_beside_a_starting_game(&launched, Some(&map)), "Play with the map: the game has the screen");
    assert!(!is_beside_a_starting_game(&launched, None), "the manager from the Steam prompt");
    assert!(!is_beside_a_starting_game(&UiOpener::User, Some(&map)), "the map from a command");
    assert!(!is_beside_a_starting_game(&UiOpener::User, None), "the window from a shortcut or a command");
}

#[test]
fn explicit_game_root_wins_over_saved_then_default()
{
    use crate::preferences::UiPreferences;
    use crate::window::resolve_initial_game_root;
    let saved = UiPreferences {
        game_root: "S:/saved".to_string(),
        ..UiPreferences::default()
    };
    // An explicit CLI folder always wins.
    assert_eq!(
        resolve_initial_game_root(Some(PathBuf::from("C:/explicit")), &saved),
        PathBuf::from("C:/explicit")
    );
    // With no CLI folder, the last-used folder is restored.
    assert_eq!(
        resolve_initial_game_root(None, &saved),
        PathBuf::from("S:/saved")
    );
    // With neither, fall back to the auto-detected default.
    assert_eq!(
        resolve_initial_game_root(None, &UiPreferences::default()),
        crate::settings::default_game_root()
    );
}

#[test]
fn telemetry_summary_aggregates_imports_and_journals()
{
    let game_root = test_root("telemetry_summary");
    let state_root = state_directory(&game_root);
    let import_root = state_root.join("library").join("test_mod");
    let journals_root = state_root.join("journals");
    fs::create_dir_all(&import_root).fixture("the test fixture is created before this assertion reads it");
    fs::create_dir_all(&journals_root).fixture("the test fixture is created before this assertion reads it");
    fs::write(
        import_root.join("import.json"),
        concat!(
            "{\n",
            "  \"version\": 1,\n",
            "  \"id\": \"test_mod\",\n",
            "  \"imported_unix\": 100,\n",
            "  \"entry_count\": 5,\n",
            "  \"operation_count\": 2\n",
            "}\n"
        ),
    )
    .fixture("the test fixture is created before this assertion reads it");
    fs::write(
        journals_root.join("run-default-200.journal"),
        concat!(
            "version=1\n",
            "txid=run-default-200\n",
            "profile=default\n",
            "mode=ephemeral-run\n",
            "created_unix=200\n",
            "profile_mod=test_mod|100|mods/test_mod/mod.json\n",
            "new=CLEO/test.cs\n",
            "backup=data/file.dat|backup/file.dat|fnv64:1\n",
            "copy=src|dst|fnv64:2\n",
            "missing_source=missing\n"
        ),
    )
    .fixture("the test fixture is created before this assertion reads it");

    let summary = load_telemetry_summary(&game_root, 1).fixture("the test fixture is created before this assertion reads it");

    assert_eq!(summary.imports, 1);
    assert_eq!(summary.journals, 1);
    assert_eq!(summary.run_journals, 1);
    assert_eq!(summary.copied_files, 1);
    assert_eq!(summary.new_files, 1);
    assert_eq!(summary.overwritten_files, 1);
    assert_eq!(summary.missing_sources, 1);
    assert_eq!(summary.pending_cleanup, 1);
    assert_eq!(summary.recent_events.len(), SAMPLE_EVENT_COUNT);
    assert_eq!(summary.recent_events.first().expect("a recent event").kind, "run");
    let [mod_row] = summary.mod_history.as_slice() else {
        panic!("expected one mod row, got {}", summary.mod_history.len());
    };
    assert_eq!(mod_row.id, "test_mod");
    assert_eq!(mod_row.imports, 1);
    assert_eq!(mod_row.runs, 1);
    assert_eq!(mod_row.copied_files, SAMPLE_COPIED_FILES);
    assert_eq!(mod_row.overwritten_files, 1);
    assert_eq!(mod_row.missing_sources, 1);
    let export = export_telemetry_summary(&game_root, &summary).fixture("the test fixture is created before this assertion reads it");
    let export_text = fs::read_to_string(export).fixture("the test fixture is created before this assertion reads it");
    assert!(export_text.contains("\"mods\""));
    assert!(export_text.contains("\"events\""));
    assert!(export_text.contains("test_mod"));
    remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn launch_failed_outcome_counts_as_failed_launch_not_run()
{
    let game_root = test_root("telemetry_failed_launch");
    let state_root = state_directory(&game_root);
    fs::create_dir_all(state_root.join("journals")).fixture("the test fixture is created before this assertion reads it");
    fs::create_dir_all(state_root.join("outcomes")).fixture("the test fixture is created before this assertion reads it");
    fs::write(
        state_root.join("journals").join("run-default-300.journal"),
        concat!(
            "version=1\n",
            "profile=default\n",
            "mode=ephemeral-run\n",
            "created_unix=300\n",
            "profile_mod=test_mod|100|mods/test_mod/mod.json\n",
            "new=CLEO/test.cs\n"
        ),
    )
    .fixture("the test fixture is created before this assertion reads it");
    fs::write(
        state_root.join("outcomes").join("run-default-300.json"),
        r#"{"version":1,"txid":"run-default-300","profile":"default","result":"launch_failed","exit_code":null,"duration_ms":0,"launch_args":["-w"],"started_unix":300,"finished_unix":300}"#,
    )
    .fixture("the test fixture is created before this assertion reads it");

    let summary = load_telemetry_summary(&game_root, 0).fixture("the test fixture is created before this assertion reads it");

    assert_eq!(summary.failed_launches, 1);
    assert_eq!(summary.run_journals, 0);
    // A rolled-back launch must not inflate file aggregates or per-mod runs.
    assert_eq!(summary.new_files, 0);
    assert!(summary.mod_history.is_empty());
    assert!(
        summary.recent_events.iter().any(
            |event| event.kind == "launch failed" && event.detail.contains("never started")
        )
    );
    remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn successful_run_outcome_enriches_event_detail_with_exit_and_duration()
{
    let game_root = test_root("telemetry_run_detail");
    let state_root = state_directory(&game_root);
    fs::create_dir_all(state_root.join("journals")).fixture("the test fixture is created before this assertion reads it");
    fs::create_dir_all(state_root.join("outcomes")).fixture("the test fixture is created before this assertion reads it");
    fs::write(
        state_root.join("journals").join("run-default-400.journal"),
        concat!(
            "version=1\n",
            "profile=default\n",
            "mode=ephemeral-run\n",
            "created_unix=400\n",
            "profile_mod=test_mod|100|mods/test_mod/mod.json\n",
            "copy=src|dst|fnv64:1\n"
        ),
    )
    .fixture("the test fixture is created before this assertion reads it");
    fs::write(
        state_root.join("outcomes").join("run-default-400.json"),
        r#"{"version":1,"txid":"run-default-400","profile":"default","result":"success","exit_code":0,"duration_ms":42000,"launch_args":[],"started_unix":400,"finished_unix":442}"#,
    )
    .fixture("the test fixture is created before this assertion reads it");

    let summary = load_telemetry_summary(&game_root, 0).fixture("the test fixture is created before this assertion reads it");

    assert_eq!(summary.run_journals, 1);
    assert_eq!(summary.failed_launches, 0);
    let run_event = summary
        .recent_events
        .iter()
        .find(|event| event.kind == "run")
        .fixture("run event present");
    assert_eq!(run_event.told(), "Played 42 s  ·  1 file copied");
    assert_eq!(run_event.outcome.as_deref(), Some("Played 42 s"), "which the list of the runs shows first");
    assert_eq!(summary.bad_ends, 0);
    remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn a_file_that_went_into_an_archive_counts_for_the_mod_it_came_from()
{
    let game_root = test_root("telemetry_archive_entries");
    let journals = state_directory(&game_root).join("journals");
    fs::create_dir_all(&journals).fixture("create the journal folder");
    fs::write(
        journals.join("run-default-500.journal"),
        concat!(
            "version=1\n",
            "profile=default\n",
            "mode=ephemeral-run\n",
            "created_unix=500\n",
            "profile_mod=cars|100|mods/cars/mod.json\n",
            "copy=src|dst|fnv64:1\n",
            "profile_mod=roads|200|mods/roads/mod.json\n",
            "archive_edits=1\n",
            "archive_entry=cars|pack.img|one.bin|src\n",
            "archive_entry=cars|pack.img|two.bin|src\n",
            "archive_entry=roads|pack.img|three.bin|src\n",
            "backup=pack.img|saved\n",
            "copy=pack.img|pack.img|fnv64:2\n",
        ),
    )
    .fixture("write the journal");

    let summary = load_telemetry_summary(&game_root, 0).fixture("read the history");

    let copied = |id: &str| {
        return summary.mod_history.iter().find(|row| return row.id == id).map(|row| {
            return (row.copied_files, row.overwritten_files);
        });
    };
    assert_eq!(copied("cars"), Some((3, 0)), "one loose file and two entries");
    assert_eq!(copied("roads"), Some((1, 0)), "the archive's own swap is no mod's file");
    assert_eq!(summary.copied_files, 4);
    remove_directory_if_exists(&game_root).fixture("remove the fixture");
}

fn test_root(name: &str) -> PathBuf
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-{name}-{}-{}",
        std::process::id(),
        unix_now()
    ));
    remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
    fs::create_dir_all(&root).fixture("the test fixture is created before this assertion reads it");
    return root;
}

fn remove_directory_if_exists(path: &Path) -> Result<(), AppError>
{
    if path.exists()
    {
        fs::remove_dir_all(path)?;
    }
    return Ok(());
}
