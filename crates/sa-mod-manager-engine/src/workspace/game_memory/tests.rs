use crate::test_support::test_fixture_root;
use crate::workspace::{OnlinePolicy, set_profile_online_policy, read_active_profile, write_profile_json};
use crate::model::ProfileJson;
use crate::capabilities::memory_layout::Guard;
use sa_mod_manager_live_memory::table::Entry;
use super::kept::{keep_own_table, kept_scan, own_table};
use super::*;

fn game_with_profile(name: &str, policy: OnlinePolicy) -> PathBuf
{
    let root = test_fixture_root(name);
    crate::prelude::fs::create_dir_all(crate::prelude::state_directory(&root).join("profiles")).expect("a folder");
    let profile = read_active_profile(&root);
    write_profile_json(&root, &ProfileJson { name: profile.clone(), ..ProfileJson::default() }).expect("a profile");
    set_profile_online_policy(&root, &profile, policy).expect("its policy");
    return root;
}

#[test]
fn a_profile_for_playing_online_leaves_the_memory_alone()
{
    let online = game_with_profile("game-memory-online", OnlinePolicy::Online);
    let why = permission::why_not(&online, Purpose::Look, &Guard::default()).expect("even looking is refused");
    assert!(why.contains("online"), "{why}");
    let alone = game_with_profile("game-memory-alone", OnlinePolicy::SinglePlayer);
    assert_eq!(permission::why_not(&alone, Purpose::Change, &Guard::default()), None);
}

#[test]
fn a_profile_that_cannot_be_read_allows_nothing()
{
    let root = game_with_profile("game-memory-damaged", OnlinePolicy::SinglePlayer);
    let profile = read_active_profile(&root);
    let path = crate::prelude::state_directory(&root).join("profiles").join(format!("{profile}.json"));
    crate::prelude::fs::write(path, "{").expect("it is damaged");
    assert!(permission::why_not(&root, Purpose::Look, &Guard::default()).is_some());
    let none = test_fixture_root("game-memory-no-profile");
    assert_eq!(permission::why_not(&none, Purpose::Look, &Guard::default()), None, "no profile says nothing about it");
}

/// The test itself runs, so it can stand for a program that watches.
#[cfg(windows)]
#[test]
fn a_running_program_that_watches_over_the_game_is_named()
{
    let own = std::env::current_exe().expect("this program").file_name().expect("its name").to_string_lossy().to_uppercase();
    let root = game_with_profile("game-memory-watched", OnlinePolicy::SinglePlayer);
    let guard = Guard { programs: vec![own.clone()], modules: Vec::new() };
    let why = permission::why_not(&root, Purpose::Look, &guard).expect("it is refused");
    assert!(why.to_uppercase().contains(&own), "{why}");
}

fn entry(name: &str) -> Entry
{
    return Entry { name: name.to_string(), at: Some("game.exe+10".to_string()), kind: Some("i32".to_string()), ..Entry::default() };
}

#[test]
fn the_persons_table_is_kept_beside_the_game()
{
    let root = test_fixture_root("game-memory-table");
    let mut own = own_table(&root).expect("an empty one");
    assert_eq!(own.put(entry("Money in hand")).expect("it is added"), "money-in-hand");
    assert_eq!(own.put(entry("Money in hand")).expect("it is added"), "money-in-hand-2");
    keep_own_table(&root, &own).expect("it is kept");
    let mut again = own_table(&root).expect("it is there");
    assert_eq!(again.table, own.table);
    assert_eq!(again.remove("money-in-hand").expect("it goes").name, "Money in hand");
    assert!(again.remove("money-in-hand").is_err());
    assert!(own.put(Entry { at: Some("[[".to_string()), ..entry("Broken") }).is_err());
}

#[test]
fn a_game_that_does_not_run_is_said_so_and_has_no_search()
{
    let root = game_with_profile("game-memory-asleep", OnlinePolicy::SinglePlayer);
    let why = GameMemory::open(&root, None, Purpose::Look).err().expect("nothing runs").to_string();
    assert!(why.contains("does not run"), "{why}");
    assert!(kept_scan(&root, Run { process_id: 1, started: 1 }).is_err());
}

#[test]
fn a_key_belongs_to_one_entry_and_goes_with_it()
{
    let mut own = super::OwnTable::default();
    let entry = Entry { name: "Gold".to_string(), at: Some("main+10".to_string()), kind: Some("i32".to_string()), ..Entry::default() };
    let gold = own.put(entry).expect("an entry");
    own.set_key(&gold, Some("ctrl+num1")).expect("a key");
    assert_eq!(own.keys.get(&gold).map(String::as_str), Some("Ctrl+Num1"));
    assert!(own.set_key("health", Some("Ctrl+Num1")).is_err(), "it is taken");
    own.set_key("health", Some("F6")).expect("an entry that a package knows can have one too");
    assert_eq!(own.hotkeys().count(), 2);
    own.set_key("health", None).expect("it can be taken away");
    own.remove(&gold).expect("the entry goes");
    assert!(own.keys.is_empty(), "and its key with it");
}

#[test]
fn the_steps_of_a_search_are_kept_and_taken_back()
{
    use sa_mod_manager_byte_editing::values::NumberKind;
    use sa_mod_manager_live_memory::scan::{Against, Area, Condition, Progress, Scan, Sought};
    use sa_mod_manager_live_memory::system::{Access, RunningProgram};
    use super::kept::{keep_next_scan, keep_scan, step_back};
    // The test itself is a program with a memory.
    let program = RunningProgram::open(std::process::id(), Access::Read).expect("this program");
    let mark = Box::new(0x5EED_1234_ABCD_0001_u64);
    let at = std::ptr::from_ref(mark.as_ref()).addr() as u64;
    let area = Area { range: at..at + 8, ..Area::default() };
    let root = test_fixture_root("game-memory-steps");
    let run = Run { process_id: std::process::id(), started: 1 };
    let mut scan = Scan::first(&program, Sought::Number(NumberKind::U64), &Condition::Unknown, &area, &Progress::default()).expect("a scan");
    keep_scan(&root, run, &scan).expect("kept");
    assert!(step_back(&root, run).is_err(), "nothing came before the first look");
    for condition in [Condition::Unchanged, Condition::Changed]
    {
        scan.again(&program, &condition, Against::Last, &Progress::default()).expect("again");
        keep_next_scan(&root, run, &scan).expect("kept");
    }
    assert_eq!(kept_scan(&root, run).expect("kept").count(), 0);
    assert_eq!(step_back(&root, run).expect("one back").count(), 1);
    assert!(step_back(&root, run).expect("two back").is_everything());
    assert!(step_back(&root, run).is_err());
    keep_next_scan(&root, run, &scan).expect("kept");
    keep_scan(&root, run, &scan).expect("a new search");
    assert!(step_back(&root, run).is_err(), "a new search has no steps yet");
    assert_eq!(*mark, 0x5EED_1234_ABCD_0001);
}
