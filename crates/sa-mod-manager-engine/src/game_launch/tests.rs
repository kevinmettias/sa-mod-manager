use super::*;

#[test]
fn ensure_supported_install_rejects_directory_without_executable()
{
    let root = temporary_root("ensure_gta_missing");
    let err = ensure_supported_install(&root).unwrap_err().to_string();
    assert!(err.contains("does not look like a supported game install"));
    fs::remove_dir_all(&root)
        .expect("the test fixture is created before this assertion reads it");
}


#[test]
fn ensure_supported_install_accepts_either_executable_name()
{
    for exe in ensure_supported_install_accepts_either_executable_name_cases()
    {
        let root = temporary_root(&format!("ensure_gta_{exe}"));
        fs::write(root.join(exe), b"")
            .expect("the test fixture is created before this assertion reads it");
        assert!(ensure_supported_install(&root).is_ok());
        fs::remove_dir_all(&root)
            .expect("the test fixture is created before this assertion reads it");
    }
}


/// Cases for `ensure_supported_install_accepts_either_executable_name`, declared apart from the logic that reads them.
fn ensure_supported_install_accepts_either_executable_name_cases() -> Vec<&'static str>
{
    return vec!["gta_sa.exe", "gta-sa.exe"];
}
#[test]
fn resolves_variant_executable_and_rejects_unknown_variant()
{
    let root = temporary_root("variant_exec");
    let game = root.join("GTAIV");
    fs::create_dir_all(game.join("update")).expect("create fixture");
    fs::write(game.join("GTAIV.exe"), b"exe").expect("write fixture");
    fs::write(game.join("EFLC.exe"), b"exe").expect("write fixture");
    fs::write(game.join("PlayGTAIV.exe"), b"exe").expect("write fixture");
    let install = crate::game::discover_install_at(&root).expect("GTA IV is detected");
    assert!(install.variants.iter().any(|variant| variant.id == "eflc"));

    let default = game_executable_path_for_variant(&root, None)
        .expect("default variant resolves")
        .expect("default executable exists");
    assert_eq!(default.file_name().and_then(OsStr::to_str), Some("GTAIV.exe"));
    let eflc = game_executable_path_for_variant(&root, Some("eflc"))
        .expect("eflc resolves")
        .expect("eflc executable exists");
    assert_eq!(eflc.file_name().and_then(OsStr::to_str), Some("EFLC.exe"));
    let err = game_executable_path_for_variant(&root, Some("bogus"))
        .expect_err("unknown variant is refused")
        .to_string();
    assert!(err.contains("known:"));

    let launcher = game_executable_path_for_launch(&root, Some("eflc"), Some("PlayGTAIV.exe"))
        .expect("launcher resolves")
        .expect("launcher exists");
    assert_eq!(launcher.file_name().and_then(OsStr::to_str), Some("PlayGTAIV.exe"));
    let missing = game_executable_path_for_launch(&root, None, Some("Nope.exe"))
        .expect_err("missing launcher is refused")
        .to_string();
    assert!(missing.contains("was not found"));
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_launch_starts_the_packages_preferred_program_when_the_install_has_it()
{
    // San Andreas lists gta_sa.exe first for finding the game and telling its
    // version, but starts as gta-sa.exe: Windows' compatibility fixes for
    // gta_sa.exe loop with the Steam overlay's Direct3D 9 hook and crash it.
    let root = temporary_root("preferred_program");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let only_classic = game_executable_path_for_variant(&root, None)
        .expect("the install resolves")
        .expect("an executable exists");
    assert_eq!(only_classic.file_name().and_then(OsStr::to_str), Some("gta_sa.exe"));

    fs::write(root.join("gta-sa.exe"), b"exe").expect("write fixture");
    let both = game_executable_path_for_variant(&root, None)
        .expect("the install resolves")
        .expect("an executable exists");
    assert_eq!(both.file_name().and_then(OsStr::to_str), Some("gta-sa.exe"));

    // A profile's own launcher still wins over the package's preference.
    let chosen = game_executable_path_for_launch(&root, None, Some("gta_sa.exe"))
        .expect("the launcher resolves")
        .expect("the launcher exists");
    assert_eq!(chosen.file_name().and_then(OsStr::to_str), Some("gta_sa.exe"));
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_game_that_plays_itself_is_waited_on_briefly_and_a_launcher_long()
{
    // Saints Row 2 starts no launcher: a session it ran for 30 seconds was
    // the play session, not a hand-off to wait 45 seconds more for.
    assert!(quick_exit_for(Some("SR2_pc.exe")) < quick_exit_for(Some("PlayGTAIV.exe")));
    assert_eq!(quick_exit_for(Some("sr2_pc.EXE")), quick_exit_for(Some("gta_sa.exe")));
    // The Rockstar launcher signs in before GTA V appears; an unknown program
    // keeps the long window too.
    assert_eq!(quick_exit_for(Some("GTA5.exe")), quick_exit_for(Some("PlayGTAV.exe")));
    assert_eq!(quick_exit_for(None), quick_exit_for(Some("PlayGTAV.exe")));
}

fn temporary_root(name: &str) -> PathBuf
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-{name}-{}-{}",
        std::process::id(),
        unix_now()
    ));
    if root.exists()
    {
        fs::remove_dir_all(&root)
            .expect("the test fixture is created before this assertion reads it");
    }
    fs::create_dir_all(&root)
        .expect("the test fixture is created before this assertion reads it");
    return root;
}

#[test]
fn the_processes_below_a_launch_are_found_through_every_level()
{
    // 10 started 20 (a manager child) and 30 (a launcher), 20 started 40 (the
    // game); 50 belongs to someone else.
    let programs = [(20, 10), (30, 10), (40, 20), (50, 1), (10, 1)];
    let mut found = super::launcher_exit::descendants_of(10, &programs);
    found.sort_unstable();
    assert_eq!(found, vec![20, 30, 40]);
}

#[cfg(windows)]
#[test]
fn the_game_ends_when_the_steam_launch_that_started_it_ends()
{
    // Steam's Stop ends the shim. A kill-on-close job around the manager
    // ended the manager too, before it rolled the run back; now the manager
    // ends the game itself and lives on to clean up.
    let root = temporary_root("launcher_exit");
    let mut shim = Command::new("ping")
        .args(["-n", "60", "127.0.0.1"])
        .stdout(std::process::Stdio::null())
        .spawn()
        .expect("the stand-in shim");
    let mut launch = Command::new(std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string()))
        .args(["/C", "ping", "-n", "60", "127.0.0.1"])
        .stdout(std::process::Stdio::null())
        .spawn()
        .expect("the stand-in launch and its game");
    super::launcher_exit::end_game_when_exits(shim.id(), &root, launch.id());
    std::thread::sleep(std::time::Duration::from_millis(1500));
    assert!(launch.try_wait().expect("poll the launch").is_none(), "the game plays while the shim runs");

    shim.kill().expect("Steam's Stop");
    shim.wait().expect("the shim has gone");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let mut ended = None;
    while ended.is_none() && std::time::Instant::now() < deadline
    {
        ended = launch.try_wait().expect("poll the launch");
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    let _ = launch.kill();
    let _ = launch.wait();
    assert!(ended.is_some(), "the game below the launch was ended once the shim had gone");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[cfg(windows)]
#[test]
fn an_exited_program_is_not_running_while_a_handle_to_it_stays_open()
{
    // A program that has exited stays openable by its id while anything
    // holds a handle to it. Opening it counted as running, so a lock or an
    // environment build folder naming a stopped manager read as live.
    let mut program = Command::new(std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string()))
        .args(["/C", "exit", "0"])
        .spawn()
        .expect("a short program");
    let pid = program.id();
    program.wait().expect("it has exited");
    // `program` still holds its handle here.
    assert!(!is_program_running_as(pid, None), "an exited program is not running");
    assert!(program_start_ticks(pid).is_none());
    drop(program);
}

#[test]
fn a_windows_file_time_reads_as_unix_seconds()
{
    // A store launcher holds a launch only when it started after the launch
    // did; its start is a Windows file time, the launch's a unix time.
    assert_eq!(super::launcher_handoff::unix_from_file_time(116_444_736_000_000_000), 0);
    assert_eq!(super::launcher_handoff::unix_from_file_time(116_444_736_000_000_000 + 10_000_000 * 1_797_541_655), 1_797_541_655);
}

#[cfg(windows)]
#[test]
fn a_crash_exit_is_told_from_an_ordinary_exit()
{
    // San Andreas crashed 5 seconds into start-up; the launch then waited
    // 45 seconds for a hand-off before it could clean up.
    use std::os::windows::process::ExitStatusExt;
    let crash = std::process::ExitStatus::from_raw(0xC000_0005);
    let hang = std::process::ExitStatus::from_raw(0xCFFF_FFFF);
    let clean = std::process::ExitStatus::from_raw(0);
    let error = std::process::ExitStatus::from_raw(3);
    assert!(is_crash_exit(crash));
    assert!(is_crash_exit(hang));
    assert!(!is_crash_exit(clean));
    assert!(!is_crash_exit(error));
}

#[test]
fn a_frozen_game_is_dumped_then_ended_and_a_recovering_one_is_left_alone()
{
    // A GTA IV session froze and left no evidence; in fullscreen it also held
    // the screen, so the player could reach nothing else to end it.
    use super::hang_capture::{ENDED_AFTER, HUNG_FOR, HangAction, HangTracker};
    let start = std::time::Instant::now();
    let mut tracker = HangTracker::default();
    assert_eq!(tracker.observe(7, Some(true), start), None, "just stopped responding");
    assert_eq!(tracker.observe(7, Some(true), start + HUNG_FOR / 2), None);
    assert_eq!(tracker.observe(7, Some(true), start + HUNG_FOR), Some(HangAction::Dump), "stuck long enough to dump");
    assert_eq!(tracker.observe(7, Some(true), start + HUNG_FOR + HUNG_FOR / 2), None, "dumped once");
    assert_eq!(tracker.observe(7, Some(true), start + ENDED_AFTER), Some(HangAction::End), "then ended");
    assert_eq!(tracker.observe(7, Some(true), start + ENDED_AFTER * 2), None, "ended once");

    assert_eq!(tracker.observe(8, Some(true), start), None);
    assert_eq!(tracker.observe(8, Some(false), start + HUNG_FOR / 2), None, "it responded again");
    assert_eq!(tracker.observe(8, Some(true), start + HUNG_FOR), None, "the count starts again");
    assert_eq!(tracker.observe(8, None, start + HUNG_FOR + HUNG_FOR / 2), None, "no window to judge");
    assert_eq!(tracker.observe(8, Some(true), start + HUNG_FOR * 2), None);
    assert_eq!(tracker.observe(8, Some(true), start + HUNG_FOR * 3), Some(HangAction::Dump));
}

#[cfg(windows)]
#[test]
fn a_running_program_can_be_dumped()
{
    let root = temporary_root("hang_dump");
    let mut program = Command::new("ping")
        .args(["-n", "10", "127.0.0.1"])
        .stdout(std::process::Stdio::null())
        .spawn()
        .expect("a running program");
    let dump = root.join("program.dmp");

    let written = super::winproc::write_program_dump(program.id(), &dump);

    let _ = program.kill();
    let _ = program.wait();
    written.expect("the dump is written");
    let bytes = fs::read(&dump).expect("read the dump");
    assert!(bytes.starts_with(b"MDMP"), "a minidump");
    assert_eq!(super::winproc::program_windows_hung(program.id()), None, "a console program shows no window of its own");
    fs::remove_dir_all(&root).expect("remove fixture");
}




