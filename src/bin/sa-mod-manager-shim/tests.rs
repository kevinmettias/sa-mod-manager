//! Tests of argument parsing, the manager hand-off, launch error text and the
//! leftover-run warning.

use super::*;

fn configuration(arguments: &[&str]) -> Result<Configuration, String>
{
    return parse_configuration(arguments.iter().map(|arg| arg.to_string()).collect());
}

#[test]
fn parses_the_steam_command_after_the_separator()
{
    let parsed = configuration(&[
        "--game",
        r"C:\Games\SA",
        "--",
        r"C:\Games\SA\gta-sa.exe",
        "-windowed",
    ])
    .expect("parse");
    assert_eq!(parsed.command.len(), 2);
    assert_eq!(parsed.choice, None);
}

#[test]
fn a_failed_launch_reports_the_managers_error_text()
{
    // The error dialog shows what the manager wrote to stderr, but the
    // child's stderr was never captured, so a Steam-launched user saw
    // an empty "could not be launched" box. A stand-in manager writes
    // its error to stderr and exits 3.
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-shim-stderr-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&root).expect("create fixture");
    let manager = root.join("manager.bat");
    std::fs::write(&manager, "@echo profile `racing` is blocked by preflight 1>&2\r\n@exit /b 3\r\n")
        .expect("write the stand-in manager");
    let configuration = Configuration {
        game_root: root.clone(),
        manager,
        display_name: "test".to_string(),
        command: Vec::new(),
        choice: None,
        dry_run: false,
    };

    let (code, error_text) = launch_active_profile(&configuration).expect("run");
    assert_eq!(code, 3);
    assert!(
        error_text.contains("blocked by preflight"),
        "the manager's error reaches the dialog: {error_text:?}"
    );
    std::fs::remove_dir_all(&root).expect("remove fixture");
}

/// A stand-in manager in its own folder: it records each call in
/// `calls.txt`, closes its window with `window_code`, and exits 0 for
/// everything else.
fn stand_in_manager(name: &str, window_code: i32) -> Configuration
{
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-shim-{name}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&root).expect("create fixture");
    let manager = root.join("manager.bat");
    std::fs::write(
        &manager,
        format!(
            "@(echo %*)>>\"%~dp0calls.txt\"\r\n@if \"%1\"==\"ui\" exit /b {window_code}\r\n@exit /b 0\r\n"
        ),
    )
    .expect("write the stand-in manager");
    return Configuration {
        game_root: root,
        manager,
        display_name: "test".to_string(),
        command: Vec::new(),
        choice: None,
        dry_run: false,
    };
}

fn manager_calls(configuration: &Configuration) -> Vec<String>
{
    let calls = std::fs::read_to_string(configuration.game_root.join("calls.txt"))
        .expect("read the stand-in's calls");
    return calls.lines().map(str::to_string).collect();
}

#[test]
fn play_in_the_manager_window_launches_the_active_profile_from_the_prompt()
{
    // The prompt opened the window and exited, so a game started from
    // the window ran under the window: Steam showed the game running
    // until the window closed, and Steam's Stop on it never finished.
    // Play now closes the window, and the prompt launches the active
    // profile itself, as "Last profile" does.
    let configuration = stand_in_manager("play", PLAY_ACTIVE_PROFILE_EXIT_CODE);

    assert_eq!(run_manager(&configuration), 0);

    let calls = manager_calls(&configuration);
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert!(
        calls[0].starts_with("ui --game ") && calls[0].ends_with(" --steam-prompt"),
        "the window opens for the prompt: {calls:?}"
    );
    assert!(
        calls[1].starts_with("launch-active --game "),
        "the prompt launches the profile the window chose: {calls:?}"
    );
    std::fs::remove_dir_all(&configuration.game_root).expect("remove fixture");
}

#[test]
fn a_manager_window_closed_without_play_launches_nothing()
{
    let closed = stand_in_manager("closed", 0);
    assert_eq!(run_manager(&closed), 0);
    assert_eq!(manager_calls(&closed).len(), 1, "only the window ran");
    std::fs::remove_dir_all(&closed.game_root).expect("remove fixture");

    // A window that fails is reported, never taken for Play.
    let failed = stand_in_manager("failed", 1);
    assert_eq!(
        open_manager_window(&failed),
        Err("the mod manager window closed with exit code 1".to_string())
    );
    std::fs::remove_dir_all(&failed.game_root).expect("remove fixture");
}

#[test]
fn the_leftover_run_warning_appears_only_while_a_run_is_still_applied()
{
    // Journals of finished runs and permanent installs stay until gc,
    // so "a previous native run is still journaled" showed on every
    // launch. A run is still applied when its last deploy event is
    // `prepared` and its journal still exists.
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-shim-pending-{}",
        std::process::id()
    ));
    let state = root.join(".sa-mod-manager");
    let journals = state.join("journals");
    std::fs::create_dir_all(&journals).expect("create fixture");
    let journal = |name: &str| {
        let path = journals.join(name);
        std::fs::write(&path, "version=1\n").expect("write journal");
        return path.display().to_string().replace('\\', "/").to_ascii_lowercase();
    };
    let finished = journal("run-a-1.journal");
    journal("install-b-1.journal");
    let event = |kind: &str, journal: &str| {
        return serde_json::json!({"kind": kind, "profile": "p", "journal": journal, "unix": 1})
            .to_string();
    };
    let history = state.join("deploy-history.jsonl");
    std::fs::write(
        &history,
        format!("{}\n{}\n", event("prepared", &finished), event("rolled-back", &finished)),
    )
    .expect("write history");
    assert!(!has_pending_journal(&root), "finished runs and installs do not warn");

    let applied = journal("run-c-2.journal");
    std::fs::write(
        &history,
        format!(
            "{}\n{}\n{}\n",
            event("prepared", &finished),
            event("rolled-back", &finished),
            event("prepared", &applied)
        ),
    )
    .expect("write history");
    assert!(has_pending_journal(&root), "a run still applied warns");
    std::fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_run_cleaned_up_through_another_spelling_of_its_journal_does_not_warn()
{
    // A run records its journal by absolute path; a cleanup records
    // the path it was given, such as one relative to the game folder.
    // Paired by the whole path, the cleaned-up run still read as
    // applied, and every launch warned about it.
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-shim-respelled-{}",
        std::process::id()
    ));
    let journals = root.join(".sa-mod-manager").join("journals");
    std::fs::create_dir_all(&journals).expect("create fixture");
    let journal = journals.join("run-p-1.journal");
    std::fs::write(&journal, "version=1\n").expect("write journal");
    let absolute = journal.display().to_string().replace('\\', "/").to_ascii_lowercase();
    let event = |kind: &str, journal: &str| {
        return serde_json::json!({"kind": kind, "profile": "p", "journal": journal, "unix": 1})
            .to_string();
    };
    std::fs::write(
        root.join(".sa-mod-manager").join("deploy-history.jsonl"),
        format!(
            "{}\n{}\n",
            event("prepared", &absolute),
            event("rolled-back", ".sa-mod-manager/journals/run-p-1.journal")
        ),
    )
    .expect("write history");

    assert!(!has_pending_journal(&root), "the cleaned-up run does not warn");
    std::fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn accepts_the_three_choices()
{
    assert_eq!(parse_choice("no-mods"), Ok(Choice::NoMods));
    assert_eq!(parse_choice("manager"), Ok(Choice::Manager));
    assert_eq!(parse_choice("last"), Ok(Choice::LastProfile));
}
