use super::*;

const NOON: u64 = 1_700_000_000;
const ROOT: &str = r"D:\Games\Skylark";

fn logged(at_unix: u64, pid: u32, module: &str, folder: &str, offset: u64) -> LoggedCrash
{
    return LoggedCrash {
        at_unix,
        program: "Skylark.exe".to_string(),
        program_path: format!(r"{ROOT}\Skylark.exe"),
        pid,
        ran_for_seconds: Some(60),
        code: 0xC000_0005,
        module: module.to_string(),
        module_path: if folder.is_empty() { String::new() } else { format!(r"{folder}\{module}") },
        offset,
    };
}

fn crashes(logged: Vec<LoggedCrash>, left: &[LeftFile]) -> Vec<RecordedCrash>
{
    return crashes_of(logged, Path::new(ROOT), left);
}

fn only(logged: LoggedCrash) -> RecordedCrash
{
    return crashes(vec![logged], &[]).pop().expect("the crash is one of the game's");
}

#[test]
fn a_crash_says_whose_file_it_was_in()
{
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| return r"C:\Windows".to_string());
    let within = |module: &str, folder: &str| return only(logged(NOON, 7, module, folder, 1)).within;
    assert_eq!(within("skylark.exe", ROOT), CrashedIn::GameProgram);
    assert_eq!(within("wings.asi", &format!(r"{ROOT}\scripts")), CrashedIn::GameFile("scripts/wings.asi".to_string()));
    assert_eq!(within("ntdll.dll", &format!(r"{windows}\SYSTEM32")), CrashedIn::Windows);
    assert_eq!(within("card.dll", &format!(r"{windows}\System32\DriverStore\FileRepository\card")), CrashedIn::Driver);
    assert_eq!(within("overlay.dll", r"C:\Overlay"), CrashedIn::OtherProgram(PathBuf::from(r"C:\Overlay\overlay.dll")));
    assert_eq!(within("unknown", ""), CrashedIn::NoFile);
}

#[test]
fn a_file_of_an_isolated_copy_is_named_from_that_copy()
{
    let copy = format!(r"{ROOT}\.sa-mod-manager\deployments\main\root");
    let crash = LoggedCrash { program_path: format!(r"{copy}\Skylark.exe"), ..logged(NOON, 7, "wings.asi", &format!(r"{copy}\scripts"), 1) };
    assert_eq!(only(crash).within, CrashedIn::GameFile("scripts/wings.asi".to_string()));
}

#[test]
fn the_same_game_in_another_folder_has_crashes_of_its_own()
{
    let elsewhere = LoggedCrash { program_path: r"D:\Games\Skylark Two\Skylark.exe".to_string(), ..logged(NOON, 7, "Skylark.exe", ROOT, 1) };
    assert!(crashes(vec![elsewhere], &[]).is_empty());
}

#[test]
fn what_crashes_while_a_crash_is_handled_is_not_another_one()
{
    let system = r"C:\Windows\System32";
    // The newest first, as Windows gives them.
    let found = crashes(vec![logged(NOON.saturating_add(2), 7, "ntdll.dll", system, 9), logged(NOON, 7, "wings.asi", ROOT, 5)], &[]);
    let modules: Vec<&str> = found.iter().map(|crash| return crash.module.as_str()).collect();
    assert_eq!(modules, ["wings.asi"], "the one that came first is the cause");
}

#[test]
fn a_place_is_known_again_even_where_there_is_no_file()
{
    let at = |module: &str, offset: u64| return only(logged(NOON, 7, module, ROOT, offset));
    assert!(at("wings.asi", 5).is_same_place(&at("Wings.asi", 5)));
    assert!(!at("wings.asi", 5).is_same_place(&at("wings.asi", 6)));
    assert!(at("unknown", 0x1625_16AD).is_same_place(&at("unknown", 0x150B_16AD)), "Windows had put it somewhere else");
    assert!(!at("unknown", 0x1625_16AD).is_same_place(&at("unknown", 0x1625_1A46)));
    assert_eq!(at("wings.asi", 0x1B27).place(), "wings.asi+0x1b27");
    assert_eq!(at("unknown", 0x1625_16AD).place(), "0x162516ad");
}

#[test]
fn the_files_of_a_crash_are_those_of_its_process_and_its_time()
{
    let left = |name: &str, written_unix: u64| return LeftFile { path: PathBuf::from(name), name: name.to_string(), written_unix };
    let files = [
        left("Skylark.exe.7.dmp", NOON),
        left("Skylark.exe.8.dmp", NOON),
        left("hang-Skylark-7-1699999950.dmp", NOON.saturating_sub(50)),
        left("crash-1699999000-skylark-7.txt", NOON.saturating_add(40)),
        left("crash-1699999000-skylark-17.txt", NOON.saturating_add(40)),
    ];
    let of = |at_unix: u64, pid: u32| {
        return crashes(vec![logged(at_unix, pid, "Skylark.exe", ROOT, 1)], &files).pop().expect("the crash is one of the game's").files;
    };
    let named = |name: &str| return Some(PathBuf::from(name));
    let all = CrashFiles {
        report: named("crash-1699999000-skylark-7.txt"),
        dump: named("Skylark.exe.7.dmp"),
        hang_dump: named("hang-Skylark-7-1699999950.dmp"),
    };
    assert_eq!(of(NOON, 7), all);
    assert_eq!(of(NOON, 8), CrashFiles { dump: named("Skylark.exe.8.dmp"), ..CrashFiles::default() });
    assert!(of(NOON.saturating_add(9 * 24 * 60 * 60), 7).is_empty(), "a process of another week can have the same number");
}
