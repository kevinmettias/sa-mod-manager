//! Smoke tests for `memory`: a program that plays the game runs in a made-up game folder, and the real
//! manager finds a value in it, changes and holds it, keeps it in a table and leaves it alone when it must.

#![cfg(windows)]
#![allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]

mod harness;

use harness::*;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicI32, Ordering};

const PLAYS_THE_GAME: &str = "SAMM_PLAYS_THE_GAME";
static GOLD: AtomicI32 = AtomicI32::new(0);

/// What a person of the game is made of: a number, what they have left, where they stand, and their gang.
const PERSON: usize = 6;
static PEOPLE: [[AtomicI32; PERSON]; 24] = [const { [const { AtomicI32::new(0) }; PERSON] }; 24];

/// Not a test of its own: the game. It prints where its gold is, sets it to every number it is told and
/// answers with what it has, until its input ends. Told to nap, it answers with how long that seemed to it.
#[test]
fn plays_the_game()
{
    if std::env::var_os(PLAYS_THE_GAME).is_none()
    {
        return;
    }
    for (index, person) in (0_u8..).zip(&PEOPLE)
    {
        let real = |number: f32| return number.to_bits().cast_signed();
        // The last four places are empty.
        let is_there = index < 20;
        let values = [i32::from(index) + 1, real(100.0 - f32::from(index)), real(2400.5 + 3.0 * f32::from(index)), real(-1700.25), i32::from(index % 4) + 1, 0];
        for (place, value) in person.iter().zip(values).filter(|_| return is_there)
        {
            place.store(value, Ordering::SeqCst);
        }
    }
    println!("people {:x}", (&raw const PEOPLE).addr());
    GOLD.store(FIRST_GOLD, Ordering::SeqCst);
    println!("gold {:x}", (&raw const GOLD).addr());
    for line in std::io::stdin().lines().map_while(Result::ok)
    {
        if let Some(file) = line.trim().strip_prefix(LOAD)
        {
            println!("has {}", i32::from(is_loaded_now(file)));
            continue;
        }
        if line.trim() == NAP
        {
            let begun = std::time::Instant::now();
            std::thread::sleep(std::time::Duration::from_millis(100));
            println!("has {}", begun.elapsed().as_millis());
            continue;
        }
        if let Some(person) = line.trim().strip_prefix("hurt ").and_then(|index| return PEOPLE.get(index.parse::<usize>().ok()?))
        {
            person[1].store(1.0_f32.to_bits().cast_signed(), Ordering::SeqCst);
            println!("has 1");
            continue;
        }
        if let Some(person) = line.trim().strip_prefix("health of ").and_then(|index| return PEOPLE.get(index.parse::<usize>().ok()?))
        {
            println!("has {}", f32::from_bits(person[1].load(Ordering::SeqCst).cast_unsigned()));
            continue;
        }
        if let Ok(gold) = line.trim().parse()
        {
            GOLD.store(gold, Ordering::SeqCst);
        }
        println!("has {}", GOLD.load(Ordering::SeqCst));
    }
}

const NAP: &str = "nap";
const LOAD: &str = "load ";

/// Load a library, as a loader of plugins does.
#[cfg(windows)]
#[allow(unsafe_code, reason = "only Windows can load a library")]
fn is_loaded_now(file: &str) -> bool
{
    #[link(name = "kernel32")]
    unsafe extern "system"
    {
        fn LoadLibraryW(name: *const u16) -> isize;
    }
    let name: Vec<u16> = file.encode_utf16().chain([0]).collect();
    // SAFETY: the name ends with a zero and lives longer than the call.
    return unsafe { LoadLibraryW(name.as_ptr()) } != 0;
}

#[cfg(not(windows))]
fn is_loaded_now(_file: &str) -> bool
{
    return false;
}

/// A number that little else in the program has.
const FIRST_GOLD: i32 = 73_519_287;

struct Game
{
    root: PathBuf,
    child: Child,
    input: Option<ChildStdin>,
    lines: std::io::Lines<BufReader<std::process::ChildStdout>>,
    people: String,
    gold: String,
}

impl Game
{
    fn begin(name: &str) -> Self
    {
        return Self::begin_in(temp_root(name));
    }

    fn begin_in(root: PathBuf) -> Self
    {
        let program = root.join("gta_sa.exe");
        fs::copy(std::env::current_exe().expect("this program"), &program).expect("the game");
        let mut child = Command::new(&program)
            .args(["--exact", "plays_the_game", "--nocapture"])
            .env(PLAYS_THE_GAME, "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("the game begins");
        let input = child.stdin.take();
        let mut lines = BufReader::new(child.stdout.take().expect("its words")).lines();
        let mut place_of = |what: &str| return lines.by_ref().map_while(Result::ok).find_map(|line| return line.split_once(what).map(|(_, at)| return at.trim().to_string()));
        let (people, gold) = (place_of("people "), place_of("gold "));
        return Self { root, child, input, lines, people: people.expect("where its people are"), gold: gold.expect("where its gold is") };
    }

    /// Tell the game a number, or nothing. Returns the gold it has.
    fn tell(&mut self, words: &str) -> i32
    {
        writeln!(self.input.as_mut().expect("it listens"), "{words}").expect("told");
        let answer = self.lines.by_ref().map_while(Result::ok).find_map(|line| return line.split_once("has ").map(|(_, gold)| return gold.trim().to_string()));
        return answer.and_then(|gold| return gold.parse().ok()).expect("it answers");
    }

    fn out(&self, args: &[&str]) -> String
    {
        return told(&self.root, args);
    }

    fn json(&self, args: &[&str]) -> serde_json::Value
    {
        let args: Vec<&str> = args.iter().copied().chain(["--json"]).collect();
        return serde_json::from_str(&self.out(&args)).expect("a JSON document");
    }
}

impl Drop for Game
{
    fn drop(&mut self)
    {
        drop(self.input.take());
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The command, for the game in this folder.
fn of_game<'a>(root: &'a Path, args: &[&'a str]) -> Vec<&'a str>
{
    return args.iter().copied().chain(["--game", root.to_str().expect("a plain path")]).collect();
}

fn told(root: &Path, args: &[&str]) -> String
{
    return String::from_utf8_lossy(&run(root, &of_game(root, args)).stdout).into_owned();
}

fn refusal(root: &Path, args: &[&str]) -> String
{
    return String::from_utf8_lossy(&run_failing(root, &of_game(root, args)).stderr).into_owned();
}

/// The speed is changed by one run of the manager and changed again by the next.
#[test]
fn the_game_goes_as_fast_as_it_is_told()
{
    let mut game = Game::begin("memory-speed");
    // The shortest of a few, as the computer may have other things to do.
    let nap = |game: &mut Game| return (0..4).map(|_| return game.tell(NAP)).min().expect("it napped");
    assert_eq!(game.json(&["memory", "speed"])["speed"], 1.0);
    let usual = nap(&mut game);
    assert!((99..500).contains(&usual), "{usual}");
    assert_eq!(game.json(&["memory", "speed", "10"])["speed"], 10.0);
    let fast = nap(&mut game);
    assert!((990..5000).contains(&fast), "{fast}");
    assert_eq!(game.json(&["memory", "speed", "0.25"])["speed"], 0.25);
    let slow = nap(&mut game);
    assert!((24..99).contains(&slow), "{slow}");
    assert!(refusal(&game.root, &["memory", "speed", "1000"]).contains("between"));
    assert_eq!(game.json(&["memory", "speed", "1x"])["speed"], 1.0);
    assert_eq!(game.tell("12"), 12, "it goes on as before");
}

#[test]
fn the_people_of_the_game_are_a_table_and_change_together()
{
    let mut game = Game::begin("memory-rows");
    let first = u64::from_str_radix(&game.people, 16).expect("a place");
    // From any place in it, without a word about how long a record is.
    let inside = format!("{:X}", first + 9 * 24 + 5);
    let found = game.json(&["memory", "rows", &inside]);
    assert_eq!(found["length"], 24, "{found}");
    assert!(found["count"].as_u64().is_some_and(|count| return (19..=24).contains(&count)), "{found}");
    let people = game.people.clone();
    let list = ["memory", "rows", people.as_str(), "--every", "24", "--length", "24"];
    let with = |game: &Game, more: &[&str]| return game.out(&[list.as_slice(), more].concat());
    let table = game.json(&[list.as_slice(), &["--limit", "3"]].concat());
    assert_eq!((&table["from"], &table["rows"][2]["cells"][1]), (&first.into(), &"98".into()), "{table}");
    let told = with(&game, &["--set", "+4=500"]);
    assert!(told.contains("20 of 24 records change") && told.contains("4 are empty and left alone"), "{told}");
    assert_eq!((game.tell("health of 0"), game.tell("health of 19"), game.tell("health of 20")), (500, 500, 0));
    with(&game, &["--set", "+4=7", "--row", "3"]);
    assert_eq!((game.tell("health of 2"), game.tell("health of 3")), (7, 500));
    // Each change is taken back by itself, and what the game has changed since is its own.
    assert!(game.out(&["memory", "undo"]).contains("taken back: +4=7"));
    assert_eq!((game.tell("health of 2"), game.tell("health of 3")), (500, 500));
    assert_eq!(game.tell("hurt 0"), 1);
    let back = game.out(&["memory", "undo"]);
    assert!(back.contains("taken back: +4=500") && back.contains("1 of 20 places were left alone"), "{back}");
    assert_eq!((game.tell("health of 0"), game.tell("health of 1"), game.tell("health of 19")), (1, 99, 81));
    assert!(refusal(&game.root, &["memory", "undo"]).contains("nothing was changed"));
    game.out(&["memory", "set", &format!("{:X}", first + 24 + 4), "250", "--type", "f32"]);
    assert_eq!((game.tell("health of 1"), game.tell("hurt 1")), (250, 1));
    assert!(refusal(&game.root, &["memory", "undo"]).contains("--all"));
    game.out(&["memory", "undo", "--all"]);
    assert_eq!(game.tell("health of 1"), 99);
    let sheet = with(&game, &["--export", "csv", "--limit", "2"]);
    assert!(sheet.starts_with("record,at,i32 +0,f32 +4,"), "{sheet}");
    assert!(refusal(&game.root, &["memory", "rows", "10", "--every", "8"]).contains("nothing at 10"));
}

fn copy_folder(from: &Path, to: &Path)
{
    fs::create_dir_all(to).expect("a folder");
    for entry in fs::read_dir(from).expect("its files").map_while(Result::ok)
    {
        let into = to.join(entry.file_name());
        if entry.path().is_dir()
        {
            copy_folder(&entry.path(), &into);
        }
        else
        {
            fs::copy(entry.path(), into).expect("a copy");
        }
    }
}

#[test]
fn the_people_that_a_package_knows_are_listed_and_changed_by_what_they_are()
{
    let mut game = Game::begin("memory-people");
    let packages = game.root.join("packages");
    copy_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("packages"), &packages);
    // Every program begins with the same letters, and this game has one version.
    let layout = format!(r#"
[[version]]
name = "made up"
base = 0x400000
known_by = {{ at = [0x400000], is = 0x00905A4D }}

[[version.value]]
id = "own-east"
name = "Place, east"
at = "{}"
type = "f32"

[[version.list]]
id = "people"
name = "People"
at = "{}"
count = 20
length = 24
near = {{ to = ["own-east"], by = ["east"] }}

[[version.list.column]]
id = "health"
name = "Health"
at = [0x4]
type = "f32"
max = 1000

[[version.list.column]]
id = "who"
name = "Who"
at = [0x10]
type = "i32"
only_shown = true
choices = [{{ value = "1", name = "Ballas" }}, {{ value = "2", name = "Grove Street" }}]

[[version.list.column]]
id = "east"
name = "East"
at = [0x8]
type = "f32"
"#, game.gold, game.people);
    // The number that is the gold elsewhere is here where you are, at 2411.5.
    game.tell(&2411.5_f32.to_bits().cast_signed().to_string());
    fs::write(packages.join("gta-sa").join("memory.toml"), layout).expect("the package");
    let packages = packages.display().to_string();
    let env = [("SA_MOD_MANAGER_PACKAGE_ROOTS", packages.as_str())];
    let root = game.root.clone();
    let told = |args: &[&str]| return String::from_utf8_lossy(&run_with_env(&root, &of_game(&root, args), &env).stdout).into_owned();
    let refused = |args: &[&str]| return String::from_utf8_lossy(&run_failing_with_env(&root, &of_game(&root, args), &env).stderr).into_owned();
    assert!(told(&["memory", "rows"]).contains("People: Health, Who, East"));
    let people: serde_json::Value = serde_json::from_str(&told(&["memory", "rows", "people", "--search", "grove", "--json"])).expect("a JSON document");
    assert_eq!((&people["count"], people["rows"].as_array().map(Vec::len), &people["rows"][0]["row"], &people["rows"][0]["away"], &people["rows"][0]["values"][1]["choice"]), (&20.into(), Some(5), &6.into(), &4.0.into(), &"Grove Street".into()), "{people}");
    // The nearest first, those near you only, and to one of them.
    assert!(told(&["memory", "rows", "people", "--within", "5"]).contains("People: 20 there now, 4 of them shown"));
    assert!(told(&["memory", "rows", "people", "--row", "20", "--go"]).contains("beside number 20"));
    assert_eq!(game.tell("where"), (2400.5_f32 + 19.0 * 3.0 + 3.0).to_bits().cast_signed());
    told(&["memory", "undo"]);
    assert_eq!(game.tell("where"), 2411.5_f32.to_bits().cast_signed());
    // What a key can do is done once by a word: for those near you, and for a value of the table.
    assert!(told(&["memory", "do", "people within 5: health=700"]).contains("4 of people"));
    assert_eq!((game.tell("health of 3"), game.tell("health of 19")), (700, 81));
    assert!(told(&["memory", "do", "own-east+=100.5"]).contains("own-east is 2512"));
    assert!(told(&["memory", "do", "own-east-=100.5"]).contains("own-east is 2411.5"));
    assert!(told(&["memory", "key", "people within 5 : health = 700", "F8"]).contains("F8: people within 5: health=700"));
    assert!(told(&["memory", "key", "own-east += 10", "F7"]).contains("F7: own-east+=10"));
    assert!(refused(&["memory", "key", "own-east+=many", "F9"]).contains("nothing that a key can do"));
    assert!(told(&["memory", "key"]).contains("F7       own-east+=10"));
    told(&["memory", "key", "own-east+=10", "none"]);
    assert!(told(&["memory", "key"]).contains("1 keys"));
    for _ in 0..3
    {
        told(&["memory", "do", "undo"]);
    }
    assert_eq!(game.tell("health of 3"), 97);
    // Those of one gang, and nobody else.
    assert!(told(&["memory", "rows", "people", "--search", "grove", "--set", "health=500"]).contains("Health = 500: 5 of People"));
    assert_eq!((game.tell("health of 1"), game.tell("health of 2"), game.tell("health of 5")), (500, 98, 500));
    assert!(told(&["memory", "undo"]).contains("Health = 500 for 5 of People"));
    assert_eq!((game.tell("health of 1"), game.tell("health of 5")), (99, 95));
    assert!(refused(&["memory", "rows", "people", "--set", "health=5000"]).contains("to 1000"));
    assert!(refused(&["memory", "rows", "people", "--set", "who=2"]).contains("only shown"));
    assert!(refused(&["memory", "rows", "people", "--set", "money=2"]).contains("there are health, who, east"));
}

#[test]
fn a_value_is_found_by_searching_twice_and_kept_in_the_table()
{
    let mut game = Game::begin("memory-search");
    assert_eq!(game.json(&["memory", "programs"])["programs"].as_array().map(Vec::len), Some(1));
    let first = game.json(&["memory", "scan", &FIRST_GOLD.to_string(), "--limit", "1000"]);
    assert!(first["count"].as_u64().is_some_and(|count| return count >= 1), "{first}");
    assert_eq!(game.tell("5021"), 5021);
    let second = game.json(&["memory", "next", "5021"]);
    let gold = u64::from_str_radix(&game.gold, 16).expect("a place");
    assert_eq!((second["count"].as_u64(), second["places"][0]["at"].as_u64()), (Some(1), Some(gold)), "{second}");
    let place = second["places"][0]["place"].as_str().expect("a place").to_string();
    assert!(place.starts_with("main+"), "it is counted from the program: {place}");

    game.out(&["memory", "add", &place, "--name", "Gold", "--type", "i32", "--max", "9999"]);
    assert_eq!(game.json(&["memory", "get", "gold"])["value"], "5021");
    game.out(&["memory", "set", "gold", "777"]);
    assert_eq!(game.tell(""), 777);
    assert!(refusal(&game.root, &["memory", "set", "gold", "10000"]).contains("9999"));

    let mut holder = manager_command(&game.root)
        .args(of_game(&game.root, &["memory", "hold", "gold=900", "--for", "100"]))
        .stdout(Stdio::piped())
        .spawn()
        .expect("the manager holds it");
    let mut words = BufReader::new(holder.stdout.take().expect("its words")).lines().map_while(Result::ok);
    assert!(words.any(|line| return line.contains("held: gold at 900")));
    game.tell("5");
    // However busy the computer is, it is put back at some time.
    let begun = std::time::Instant::now();
    while game.tell("") != 900
    {
        assert!(begun.elapsed() < std::time::Duration::from_secs(60), "the game kept what it had set");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    holder.kill().expect("it is let go");
    holder.wait().expect("it ended");
    assert_eq!(game.tell("5"), 5);
    assert_eq!(game.tell(""), 5, "nobody holds it any more");
    game.out(&["memory", "hold", "gold=900", "--for", "1"]);
    assert_eq!(game.tell(""), 900, "it was held until the time was over");
}

#[test]
fn a_script_is_switched_on_by_one_command_and_off_by_another()
{
    let mut game = Game::begin("memory-script");
    let script = game.root.join("gold.txt");
    fs::write(&script, format!("[ENABLE]\n{0}:\ndd #4444\n[DISABLE]\n{0}:\ndd #1111\n", game.gold)).expect("the script");
    game.out(&["memory", "add", "--script", script.to_str().expect("a plain path"), "--name", "Much gold"]);
    game.out(&["memory", "on", "much-gold"]);
    assert_eq!(game.tell(""), 4444);
    assert!(refusal(&game.root, &["memory", "on", "much-gold"]).contains("on already"));
    let table = game.json(&["memory", "table"]);
    assert!(table["entries"].as_array().expect("entries").iter().any(|row| return row["is_on"] == true), "{table}");
    game.out(&["memory", "off", "much-gold"]);
    assert_eq!(game.tell(""), 1111);
    assert!(refusal(&game.root, &["memory", "off", "much-gold"]).contains("is not on"));
}

/// Where the program in this file begins, counted from its first byte in memory. It never comes there again.
fn beginning_of(program: &Path) -> u32
{
    let file = fs::read(program).expect("the game");
    let number = |at: usize| return u32::from_le_bytes(file[at..at + 4].try_into().expect("four bytes"));
    let header = usize::try_from(number(0x3C)).expect("a small number");
    return number(header + 0x28);
}

#[test]
fn a_mod_that_changed_the_running_program_is_named()
{
    let root = temp_root("memory-changes");
    // The game asks for this file of the system, and takes the one in its own folder: that one plays the mod.
    let system = std::env::var_os("SystemRoot").map(PathBuf::from).expect("Windows");
    fs::copy(system.join("System32").join("userenv.dll"), root.join("USERENV.dll")).expect("the mod");
    let game = Game::begin_in(root);
    let before = game.json(&["memory", "changes"]);
    let code = |report: &serde_json::Value| return report["places"].as_array().expect("places").iter().filter(|place| return place["is_code"] == true).count();
    assert_eq!(code(&before), 0, "{before}");

    let script = game.root.join("hook.txt");
    let begins = beginning_of(&game.root.join("gta_sa.exe"));
    fs::write(&script, format!("[ENABLE]\nmain+{begins:X}:\njmp USERENV.dll+1000\n[DISABLE]\nmain+{begins:X}:\ndb 90 90 90 90 90\n")).expect("the script");
    game.out(&["memory", "add", "--script", script.to_str().expect("a plain path"), "--name", "Hook"]);
    game.out(&["memory", "on", "hook"]);
    let after = game.json(&["memory", "changes"]);
    assert_eq!(code(&after), 1, "{after}");
    let hook = after["places"].as_array().expect("places").iter().find(|place| return place["is_code"] == true).expect("the hook");
    assert_eq!((&hook["author"]["kind"], &hook["author"]["file"]), (&"game".into(), &"USERENV.dll".into()), "{hook}");
    assert_eq!(hook["text_now"], "jmp USERENV.dll+0x1000", "{hook}");

    let told = game.out(&["memory", "changes"]);
    assert!(told.contains("USERENV.dll") && told.contains("was changed at"), "{told}");
    let of_one = game.out(&["memory", "changes", "--by", "userenv"]);
    assert!(of_one.contains("jmp USERENV.dll+0x1000") && of_one.contains("1 places"), "{of_one}");
    assert!(refusal(&game.root, &["memory", "changes", "--in", "none.dll"]).contains("loaded no `none.dll`"));
}

#[test]
fn a_plugin_that_the_game_did_not_load_is_told_with_the_reason()
{
    let root = temp_root("memory-loaded");
    let system = std::env::var_os("SystemRoot").map(PathBuf::from).expect("Windows").join("System32");
    fs::create_dir_all(root.join("scripts")).expect("the folder of a loader");
    fs::copy(system.join("userenv.dll"), root.join("scripts").join("Good.asi")).expect("a plugin");
    fs::copy(system.join("userenv.dll"), root.join("scripts").join("late.asi")).expect("a plugin");
    fs::write(root.join("broken.asi"), b"MZ and nothing more").expect("a plugin");
    fs::write(root.join("readme.txt"), b"no plugin").expect("a text");
    let mut game = Game::begin_in(root);
    let before = game.json(&["memory", "loaded"]);
    assert_eq!((&before["loaded"], &before["count"], &before["is_loader_missing"]), (&0.into(), &3.into(), &true.into()), "{before}");

    let plugin = game.root.join("scripts").join("Good.asi");
    assert_eq!(game.tell(&format!("{LOAD}{}", plugin.display())), 1);
    let after = game.json(&["memory", "loaded"]);
    assert_eq!((&after["loaded"], &after["is_loader_missing"]), (&1.into(), &false.into()), "{after}");
    let told = game.out(&["memory", "loaded"]);
    assert!(told.contains("1 of 3 plugins are loaded") && !told.contains("good.asi"), "{told}");
    assert!(told.contains("not loaded: broken.asi  of no mod") && told.contains("the file is damaged"), "{told}");
    assert!(told.contains("not loaded: scripts/late.asi") && told.contains("its loader left it out"), "{told}");
    assert!(!told.contains("gta_sa.exe"), "the game itself is not from another program: {told}");
    assert!(game.out(&["memory", "loaded", "--all"]).contains("loaded: scripts/good.asi"));
}

/// Run a command while the game is told a number again and again, so that it comes by the place that is watched.
fn while_it_plays(game: &mut Game, args: &[&str]) -> serde_json::Value
{
    let root = game.root.clone();
    return std::thread::scope(|scope| {
        let command = scope.spawn(|| {
            let args: Vec<&str> = args.iter().copied().chain(["--json"]).collect();
            return serde_json::from_str::<serde_json::Value>(&told(&root, &args)).expect("a JSON document");
        });
        while !command.is_finished()
        {
            game.tell("7");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        return command.join().expect("the command ends");
    });
}

#[test]
fn a_search_is_taken_back_compared_with_its_beginning_and_the_game_stands_still()
{
    let mut game = Game::begin("memory-steps");
    let count = |report: &serde_json::Value| return report["count"].as_u64().expect("a count");
    let first = game.json(&["memory", "scan", "73519287", "--type", "i32", "--still"]);
    assert!(count(&first) >= 1, "{first}");
    assert_eq!(game.tell("500"), 500, "it goes on after the search");
    assert_eq!(count(&game.json(&["memory", "next", "500"])), 1);
    assert_eq!(count(&game.json(&["memory", "next", "up"])), 0);
    assert_eq!(count(&game.json(&["memory", "back"])), 1);
    assert_eq!(count(&game.json(&["memory", "next", "down", "--first"])), 1);
    game.tell("73519287");
    assert_eq!(count(&game.json(&["memory", "next", "same", "--first"])), 1);
    assert_eq!(count(&game.json(&["memory", "next", "same", "--first"])), 1);
    game.out(&["memory", "forget"]);
    assert!(refusal(&game.root, &["memory", "back"]).contains("no search"));

    assert!(refusal(&game.root, &["memory", "group", "i32:1"]).contains("2 to"));
    game.out(&["memory", "pause"]);
    assert!(refusal(&game.root, &["memory", "pause"]).contains("already"));
    assert!(game.out(&["memory", "resume"]).contains("goes on"));
    assert_eq!(game.tell("9"), 9, "it goes on");
}

#[test]
fn what_changed_in_a_structure_is_told()
{
    let mut game = Game::begin("memory-structures");
    let gold = game.gold.clone();
    assert!(refusal(&game.root, &["memory", "structure", "--since"]).contains("no structure was kept"));
    game.out(&["memory", "structure", &gold, "--length", "8", "--keep"]);
    assert_eq!(game.json(&["memory", "structure", "--since"])["members"], serde_json::json!([]));
    game.tell("4321");
    let changed = game.json(&["memory", "structure", "--since"]);
    let first = &changed["members"][0];
    assert_eq!((&first["offset"], &first["value"], &first["other"]), (&0.into(), &"4321".into(), &FIRST_GOLD.to_string().into()), "{changed}");
    let against = game.out(&["memory", "structure", &gold, "--against", &gold, "--length", "8"]);
    assert!(against.contains("0 of"), "{against}");
}

#[test]
fn a_script_is_made_for_the_instruction_that_changes_a_value()
{
    let mut game = Game::begin("memory-make-script");
    let gold = game.gold.clone();
    let writers = while_it_plays(&mut game, &["memory", "watch", &gold, "--limit", "1", "--for", "20"]);
    let place = writers[0]["place"].as_str().expect("an instruction").to_string();
    assert!(game.out(&["memory", "script", &place, "--name", "Keep the gold"]).contains("keep-the-gold"));
    let before = game.tell("30");
    game.out(&["memory", "on", "keep-the-gold"]);
    assert_eq!(game.tell("99"), before, "nobody writes the gold any more");
    game.out(&["memory", "off", "keep-the-gold"]);
    assert_eq!(game.tell("99"), 99);
}

#[test]
fn the_game_is_followed_from_the_instruction_that_changes_a_value()
{
    let mut game = Game::begin("memory-trace");
    let gold = game.gold.clone();
    let writers = while_it_plays(&mut game, &["memory", "watch", &gold, "--limit", "1", "--for", "20"]);
    let place = writers[0]["place"].as_str().expect("an instruction").to_string();
    let trace = while_it_plays(&mut game, &["memory", "trace", &place, "--limit", "6", "--for", "20"]);
    let steps = trace["steps"].as_array().expect("steps");
    assert_eq!((&steps[0]["place"], &steps[0]["text"]), (&writers[0]["place"], &writers[0]["text"]), "{trace}");
    assert!((2..=6).contains(&steps.len()) && steps[0]["registers"]["rsp"].is_u64(), "{trace}");
    assert_eq!(game.tell("12"), 12, "it plays on");
    let never = game.json(&["memory", "trace", &place, "--for", "1"]);
    assert_eq!(never["end"], "never-there", "nobody told the game anything");
}

#[test]
fn values_are_remembered_under_a_name_and_put_back_together()
{
    let mut game = Game::begin("memory-remember");
    game.out(&["memory", "add", &game.gold, "--name", "Gold", "--type", "i32", "--group", "Player/Purse"]);
    assert!(refusal(&game.root, &["memory", "remember", "Rich", "Nobody"]).contains("is no entry"));
    game.tell("4500");
    let told = game.out(&["memory", "remember", "Before the race", "player"]);
    assert!(told.contains("gold=4500") && told.contains("memory recall before-the-race"), "{told}");
    game.tell("3");
    let list = game.json(&["memory", "remembered"]);
    assert_eq!((&list[0]["id"], &list[0]["values"][0]["value"]), (&"before-the-race".into(), &"4500".into()), "{list}");
    assert!(game.out(&["memory", "recall", "before the race"]).contains("1 values put back"));
    assert_eq!(game.tell("what"), 4500, "the game has it again");
    game.out(&["memory", "key", "remembered:before-the-race", "F6"]);
    assert_eq!(game.json(&["memory", "remembered"])[0]["key"], "F6");
    game.out(&["memory", "remember", "before-the-race", "--delete"]);
    assert_eq!(game.json(&["memory", "remembered"]), serde_json::json!([]));
    assert!(refusal(&game.root, &["memory", "recall", "before-the-race"]).contains("nothing is remembered"));
}

#[test]
fn an_instruction_tells_which_places_it_works_on()
{
    let mut game = Game::begin("memory-places");
    let gold = game.gold.clone();
    let writers = while_it_plays(&mut game, &["memory", "watch", &gold, "--limit", "1", "--for", "20"]);
    let place = writers[0]["place"].as_str().expect("an instruction").to_string();
    let used = while_it_plays(&mut game, &["memory", "watch", &place, "--places", "--limit", "1", "--for", "20"]);
    assert_eq!(used["instruction"], writers[0]["text"], "{used}");
    let only = used["places"].as_array().expect("places");
    let at = u64::from_str_radix(&gold, 16).expect("an address");
    assert_eq!((only.len(), &only[0]["at"], &only[0]["value"]), (1, &at.into(), &"7".into()), "{used}");
    assert!(refusal(&game.root, &["memory", "watch", "main", "--places"]).contains("works on no place"));
    assert_eq!(game.tell("12"), 12, "it plays on");
}

#[test]
fn a_table_goes_to_another_memory_tool_and_comes_back()
{
    let game = Game::begin("memory-tables");
    game.out(&["memory", "add", &game.gold, "--name", "Gold", "--type", "i32"]);
    let path = game.root.join("table.CT");
    let path = path.to_str().expect("a plain path");
    game.out(&["memory", "export", path]);
    assert!(fs::read_to_string(path).expect("the table").contains("<CheatTable"));
    game.out(&["memory", "remove", "gold"]);
    assert!(refusal(&game.root, &["memory", "remove", "gold"]).contains("has no entry"));
    game.out(&["memory", "import", path]);
    let table = game.json(&["memory", "table", "--search", "gold"]);
    assert_eq!(table["entries"][0]["value"], FIRST_GOLD.to_string());
}

#[test]
fn a_game_for_playing_online_is_left_alone()
{
    let mut game = Game::begin("memory-online");
    told(&game.root, &["init"]);
    told(&game.root, &["profile-online", "default", "online"]);
    for args in [&["memory", "get", game.gold.as_str()][..], &["memory", "set", game.gold.as_str(), "1"], &["memory", "scan", "5"]]
    {
        assert!(refusal(&game.root, args).contains("for playing online"), "{args:?}");
    }
    assert_eq!(game.tell(""), FIRST_GOLD);
}

#[test]
fn a_game_that_does_not_run_is_said_to()
{
    let root = temp_root("memory-nothing");
    fs::write(root.join("gta_sa.exe"), b"MZ").expect("the game");
    assert!(refusal(&root, &["memory", "scan", "5"]).contains("does not run"));
}

/// What describes a file also describes a structure of the running game, and a part of it becomes a file.
#[test]
fn a_place_is_read_with_a_template_and_copied_into_a_file()
{
    let game = Game::begin("memory-template");
    let path = |name: &str| return game.root.join(name).to_str().expect("a plain path").to_string();
    let [from_there, by_address, copy] = ["there.hexpat", "address.hexpat", "gold.bin"].map(path);
    fs::write(&from_there, "s32 gold @ 0x00;").expect("a template");
    fs::write(&by_address, "s32 gold @ $;").expect("another one");
    let first = game.json(&["memory", "template", &game.gold, "--with", &from_there]);
    assert_eq!((first["fields"][0]["at"].as_u64(), first["fields"][0]["value"].as_str()), (Some(0), Some("73519287")), "{first}");
    let second = game.json(&["memory", "template", &game.gold, "--with", &by_address, "--absolute"]);
    let at = u64::from_str_radix(&game.gold, 16).expect("a place");
    assert_eq!((second["fields"][0]["at"].as_u64(), second["fields"][0]["value"].as_str()), (Some(at), Some("73519287")), "{second}");

    game.out(&["memory", "copy", &game.gold, "--length", "4", "--out", &copy]);
    assert_eq!(fs::read(&copy).expect("the copy"), FIRST_GOLD.to_le_bytes());
    assert!(refusal(&game.root, &["memory", "copy", &game.gold, "--length", "4", "--out", &copy]).contains("cannot write"), "a file that is there stays");
    assert!(refusal(&game.root, &["memory", "copy", "10", "--length", "4", "--out", &path("none.bin")]).contains("nothing"));
    assert!(!game.root.join("none.bin").exists());
}
