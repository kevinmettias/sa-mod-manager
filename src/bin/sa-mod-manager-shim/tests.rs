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

/// A stand-in manager in its own folder that runs `script` (a batch body).
fn scripted_manager(name: &str, script: &str) -> Configuration
{
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-shim-{name}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&root).expect("create fixture");
    let manager = root.join("manager.bat");
    std::fs::write(&manager, script).expect("write the stand-in manager");
    return Configuration {
        game_root: root,
        manager,
        display_name: "Saints Row 2".to_string(),
        command: Vec::new(),
        choice: None,
        dry_run: false,
    };
}

#[test]
fn the_prompt_asks_the_manager_for_its_launch_window()
{
    // The prompt was a plain Windows dialog; it is now the manager's own
    // window, which prints the choice it was given.
    let configuration = scripted_manager(
        "choose",
        "@(echo %*)>>\"%~dp0calls.txt\"\r\n@echo last-profile\r\n@exit /b 0\r\n",
    );

    let content = PromptContent {
        profile: Some("Full"),
        is_run_pending: true,
    };

    let choice = choose_in_manager(&configuration, &content).expect("the window answered");

    assert_eq!(choice, Some(Choice::LastProfile));
    let calls = manager_calls(&configuration);
    let [call] = calls.as_slice() else {
        panic!("expected one manager call, got {calls:?}");
    };
    assert!(call.starts_with("launch-dialog choose --name "), "{calls:?}");
    assert!(call.ends_with("--profile Full --run-pending"), "{calls:?}");
    std::fs::remove_dir_all(&configuration.game_root).expect("remove fixture");
}

#[test]
fn a_start_is_noted_by_a_look_of_the_manager()
{
    let configuration = scripted_manager("noted", "@(echo %*)>>\"%~dp0calls.txt\"\r\n@exit /b 0\r\n");
    let mut look = note_start(&configuration).expect("the manager started");
    look.wait().expect("the look ended");
    let calls = manager_calls(&configuration);
    let [call] = calls.as_slice() else {
        panic!("expected one manager call, got {calls:?}");
    };
    assert!(call.starts_with("steam history --game "), "{call}");
    std::fs::remove_dir_all(&configuration.game_root).expect("remove fixture");

    let nowhere = Configuration { manager: configuration.game_root.join("missing.exe"), ..configuration };
    assert!(note_start(&nowhere).is_none(), "a manager that is gone stops nothing");
}

#[test]
fn a_launch_error_leaves_out_the_command_line_help_hint()
{
    let text = launch_error_text("usage error: busy\nrun `sa-mod-manager help` for usage\n");
    assert_eq!(text, "usage error: busy");
    assert_eq!(launch_error_text("error: busy\nsecond line\n"), "busy\nsecond line");
}

#[test]
fn the_launch_windows_answer_is_read_back()
{
    assert_eq!(window_choice("manager\r\n"), Ok(Some(Choice::Manager)));
    assert_eq!(window_choice("no-mods"), Ok(Some(Choice::NoMods)));
    assert_eq!(window_choice("no-mods-with-map"), Ok(Some(Choice::NoModsWithMap)));
    assert_eq!(window_choice("no-mods-with-phone"), Ok(Some(Choice::NoModsWithPhone)));
    assert_eq!(window_choice("last-profile-with-phone"), Ok(Some(Choice::LastProfileWithPhone)));
    assert_eq!(window_choice("active profile: night\r\nlast-profile\r\n"), Ok(Some(Choice::LastProfile)), "after another profile was picked");
    assert_eq!(window_choice("  \r\n"), Ok(None), "closed without a choice");
    assert!(window_choice("bogus").is_err());
}

#[test]
fn an_error_goes_to_the_managers_window_in_full_and_into_the_launch_log()
{
    // A failed launch showed only a message box whose text could not be
    // selected, and the log kept only its title.
    let configuration = scripted_manager(
        "error-window",
        "@(echo %*)>>\"%~dp0calls.txt\"\r\n@more > \"%~dp0message.txt\"\r\n@exit /b 0\r\n",
    );
    let marker = format!("session busy {}", std::process::id());
    let message = format!("usage error: {marker}\nsecond line of the error");

    assert!(is_error_shown_in_manager(&configuration, "The active profile could not be launched", &message));
    append_log(&format!("error shown: test\n{message}"));

    let shown = std::fs::read_to_string(configuration.game_root.join("message.txt")).expect("read the message");
    assert!(shown.contains(&marker) && shown.contains("second line of the error"), "{shown}");
    let calls = manager_calls(&configuration);
    let first = calls.first().expect("the manager was called");
    assert!(first.starts_with("launch-dialog error --name "), "{calls:?}");
    let log = std::fs::read_to_string(log_directory().join(LOG_FILE)).expect("read the launch log");
    assert!(log.contains(&format!("usage error: {marker}\n    second line of the error")), "{log}");
    std::fs::remove_dir_all(&configuration.game_root).expect("remove fixture");
}

#[test]
fn a_manager_that_cannot_show_the_error_falls_back_to_the_message_box()
{
    let configuration = scripted_manager("error-fallback", "@exit /b 1\r\n");
    assert!(!is_error_shown_in_manager(&configuration, "title", "message"));
    std::fs::remove_dir_all(&configuration.game_root).expect("remove fixture");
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
fn play_in_a_window_that_stays_open_launches_the_active_profile()
{
    // The stand-in signals the launcher it was given, as the window does, and
    // goes on for longer than the game takes.
    let press_play = concat!(
        "@(echo %*)>>\"%~dp0calls.txt\"\r\n",
        "@if not \"%~1\"==\"ui\" exit /b 0\r\n",
        "@powershell -NoProfile -Command \"[Threading.EventWaitHandle]::OpenExisting('Local\\sa-mod-manager-play-%~6').Set() | Out-Null; Start-Sleep 3\"\r\n",
        "@echo closed>\"%~dp0closed.txt\"\r\n",
    );
    let configuration = scripted_manager("stays", press_play);

    assert_eq!(run_manager(&configuration), 0);

    assert!(!configuration.game_root.join("closed.txt").exists(), "the window was still open when the game ended");
    let calls = manager_calls(&configuration);
    let [window, launch] = calls.as_slice() else
    {
        panic!("expected two manager calls, got {calls:?}");
    };
    let own = format!(" --steam-prompt --opened-by {}", std::process::id());
    assert!(window.starts_with("ui --game ") && window.ends_with(&own), "{window}");
    assert!(launch.starts_with("launch-active --game "), "{launch}");
    // The stand-in writes into the folder when it closes.
    let is_closed = || return configuration.game_root.join("closed.txt").exists();
    let late = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while !is_closed() && std::time::Instant::now() < late
    {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(is_closed(), "the window goes on after the game");
    // It holds the folder for a moment after it wrote the file.
    while let Err(error) = std::fs::remove_dir_all(&configuration.game_root)
    {
        assert!(std::time::Instant::now() < late, "remove fixture: {error}");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

#[test]
fn play_in_the_manager_window_launches_the_active_profile_from_the_prompt()
{
    // A window that Steam counts as the game has to close for its Play, and the
    // prompt then launches the active profile itself, as "Last profile" does.
    let configuration = stand_in_manager("play", PLAY_ACTIVE_PROFILE_EXIT_CODE);

    assert_eq!(run_manager(&configuration), 0);

    let calls = manager_calls(&configuration);
    let [window, launch] = calls.as_slice() else {
        panic!("expected two manager calls, got {calls:?}");
    };
    assert!(
        window.starts_with("ui --game ") && window.contains(" --steam-prompt"),
        "the window opens for the prompt: {calls:?}"
    );
    assert!(
        launch.starts_with("launch-active --game "),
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
        ask_manager_window(&failed),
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
    assert_eq!(parse_choice("vanilla"), Ok(Choice::NoMods));
    assert_eq!(parse_choice("manager"), Ok(Choice::Manager));
    assert_eq!(parse_choice("last"), Ok(Choice::LastProfile));
    assert_eq!(parse_choice("last-profile-with-map"), Ok(Choice::LastProfileWithMap));
    assert_eq!(parse_choice("last-with-phone"), Ok(Choice::LastProfileWithPhone));
    assert_eq!(parse_choice("last-profile-with-phone"), Ok(Choice::LastProfileWithPhone));
    assert_eq!(parse_choice("no-mods-with-map"), Ok(Choice::NoModsWithMap));
    assert_eq!(parse_choice("vanilla-with-map"), Ok(Choice::NoModsWithMap));
    assert_eq!(parse_choice("no-mods-with-phone"), Ok(Choice::NoModsWithPhone));
    assert_eq!(parse_choice("vanilla-with-phone"), Ok(Choice::NoModsWithPhone));
}

/// Wait for the calls of a stand-in that an outsider started.
fn wait_for_calls(configuration: &Configuration) -> Vec<String>
{
    let begun = std::time::Instant::now();
    while !configuration.game_root.join("calls.txt").exists()
    {
        assert!(begun.elapsed() < std::time::Duration::from_secs(15), "the stand-in wrote no call");
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    // The line may still be on its way.
    let mut calls = Vec::new();
    while calls.is_empty() && begun.elapsed() < std::time::Duration::from_secs(15)
    {
        calls = std::fs::read_to_string(configuration.game_root.join("calls.txt"))
            .map(|text| return text.lines().map(str::to_string).collect())
            .unwrap_or_default();
        if calls.is_empty()
        {
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
    }
    return calls;
}

#[test]
fn the_map_beside_the_game_opens_without_a_profile()
{
    let configuration = scripted_manager("no-mods-map", "@(echo %*)>>\"%~dp0calls.txt\"\r\n");
    open_map_beside(&configuration);
    let calls = wait_for_calls(&configuration);
    let [call] = calls.as_slice() else
    {
        panic!("expected one manager call, got {calls:?}");
    };
    let own = format!(" --steam-prompt --opened-by {}", std::process::id());
    assert!(call.starts_with("ui --game ") && call.ends_with(&format!("{own} --map")), "{call}");
    let until = std::time::Instant::now() + std::time::Duration::from_secs(15);
    while let Err(error) = std::fs::remove_dir_all(&configuration.game_root)
    {
        assert!(std::time::Instant::now() < until, "remove fixture: {error}");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

#[test]
fn the_phone_choices_open_it_in_a_console_that_ends_with_the_launcher()
{
    let configuration = scripted_manager("phone-only", "@(echo %*)>>\"%~dp0calls.txt\"\r\n");
    start_phone(&configuration);
    let calls = wait_for_calls(&configuration);
    let [call] = calls.as_slice() else
    {
        panic!("expected one manager call, got {calls:?}");
    };
    let own = format!(" --stop-with {}", std::process::id());
    assert!(call.starts_with("phone --game ") && call.ends_with(&own), "{call}");
    let until = std::time::Instant::now() + std::time::Duration::from_secs(15);
    while let Err(error) = std::fs::remove_dir_all(&configuration.game_root)
    {
        assert!(std::time::Instant::now() < until, "remove fixture: {error}");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}
