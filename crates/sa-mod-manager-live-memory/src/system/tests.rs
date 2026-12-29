use super::pause::{StandStill, is_paused, pause, resume};
use super::trace::{End, TraceOptions, trace};
use super::watch::{Use, WatchOptions, watch};
use super::*;
use crate::place::Names;
use crate::scan::{Against, Area, Condition, Progress, Scan, Sought, Wanted};
use crate::script::{switch_off, switch_on};
use sa_mod_manager_byte_editing::values::NumberKind;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

/// Set for the copy of this test program that plays the game.
const PLAYS_THE_GAME: &str = "SAMM_PLAYS_THE_GAME";
static HEALTH: AtomicU32 = AtomicU32::new(0);

/// A place with a number that nothing else in the program has.
const FIRST_HEALTH: u32 = 0x2AF1_9C33;

/// Not a test of its own: the program that the others look into. It loses one health every few milliseconds.
#[test]
fn plays_the_game()
{
    if std::env::var_os(PLAYS_THE_GAME).is_none()
    {
        return;
    }
    HEALTH.store(FIRST_HEALTH, Ordering::SeqCst);
    println!("health {:x}", (&raw const HEALTH).addr());
    // It ends by itself, should the test that began it be gone.
    for _ in 0..4_000
    {
        std::thread::sleep(Duration::from_millis(5));
        HEALTH.fetch_sub(1, Ordering::SeqCst);
    }
}

struct Game
{
    child: Child,
    health: u64,
}

impl Game
{
    fn begin() -> Self
    {
        let own = std::env::current_exe().expect("this program");
        let mut child = Command::new(own)
            .args(["--exact", "system::tests::plays_the_game", "--nocapture"])
            .env(PLAYS_THE_GAME, "1")
            .stdout(Stdio::piped())
            .spawn()
            .expect("begun");
        let lines = BufReader::new(child.stdout.take().expect("its words")).lines();
        // The name of the test may stand before it on the same line.
        let health = lines.map_while(Result::ok).find_map(|line| return line.split_once("health ").and_then(|(_, at)| return u64::from_str_radix(at.trim(), 16).ok()));
        return Self { health: health.expect("where its health is"), child };
    }

    fn open(&self, access: Access) -> RunningProgram
    {
        return RunningProgram::open(self.child.id(), access).expect("opened");
    }

    fn health(&self) -> u32
    {
        let bytes = self.open(Access::Read).bytes(self.health, 4).expect("read");
        return u32::from_le_bytes(bytes.try_into().expect("four bytes"));
    }
}

impl Drop for Game
{
    fn drop(&mut self)
    {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn a_program_that_runs_is_read_and_changed()
{
    let game = Game::begin();
    let looking = game.open(Access::Read);
    assert_eq!(looking.width(), if cfg!(target_pointer_width = "64") { Width::Bits64 } else { Width::Bits32 });
    let main = looking.modules().first().expect("the program itself").clone();
    assert!(main.holds(game.health));
    assert_eq!(looking.bytes(main.base, 2).as_deref(), Some(b"MZ".as_slice()));
    assert!(looking.write(game.health, &[0; 4]).expect_err("only looking").contains("opened to look"));
    assert!(looking.bytes(0x10, 4).is_none());
    let regions = looking.regions();
    let own = regions.iter().find(|region| return game.health >= region.at && game.health < region.end());
    assert!(own.is_some_and(|region| return region.is_writable && !region.is_mapped));
    let changing = game.open(Access::Change);
    changing.write(game.health, &5_000_u32.to_le_bytes()).expect("written");
    assert!((4_000..=5_000).contains(&game.health()), "{}", game.health());
    let code = regions.iter().find(|region| return region.is_executable && !region.is_writable).expect("code");
    let before = changing.bytes(code.at, 4).expect("read");
    changing.write(code.at, &before).expect("what is protected can be written too");
    assert!(changing.write(0x10, &[0]).is_err());
}

#[test]
fn a_program_that_does_not_run_is_not_opened()
{
    assert!(RunningProgram::open(0xFFFF_FFF0, Access::Read).expect_err("nobody").contains("no program"));
}

#[test]
fn a_value_that_falls_is_found_in_a_program_that_runs()
{
    let game = Game::begin();
    let program = game.open(Access::Read);
    let kind = NumberKind::U32;
    let wanted = |number: u32| return Wanted::parse(kind, &number.to_string()).expect("a number");
    let between = Condition::Between(wanted(FIRST_HEALTH - 4_000), wanted(FIRST_HEALTH));
    let mut scan = Scan::first(&program, Sought::Number(kind), &between, &Area::default(), &Progress::default()).expect("a scan");
    assert!(scan.places(usize::MAX).iter().any(|place| return place.at == game.health), "{} places", scan.count());
    for _ in 0..3
    {
        std::thread::sleep(Duration::from_millis(40));
        scan.again(&program, &Condition::Decreased, Against::Last, &Progress::default()).expect("again");
    }
    let left: Vec<u64> = scan.places(10).iter().map(|place| return place.at).collect();
    assert_eq!(left, [game.health]);
}

#[test]
fn the_instruction_that_writes_is_found_and_switched_off()
{
    let game = Game::begin();
    let program = game.open(Access::Change);
    let options = WatchOptions { place: game.health, length: 4, purpose: Use::Write, most_time: Duration::from_secs(10) };
    let hits = watch(&program, &options, &AtomicBool::new(false), &|hits| return hits.iter().any(|hit| return hit.count >= 3)).expect("watched");
    let [hit] = hits.as_slice() else { panic!("one instruction: {hits:#?}") };
    assert!(hit.count >= 3 && hit.text.starts_with("lock "), "{hit:?}");
    assert!(hit.registers.iter().any(|(name, _)| return name.ends_with("sp")));
    // The program goes on as before.
    let after = game.health();
    std::thread::sleep(Duration::from_millis(60));
    assert!(game.health() < after, "it still runs");
    // And without that instruction, nobody loses health.
    let length = instructions_length(&program, hit.at);
    let script = format!("{:X}:\n  nop {length:X}\n", hit.at);
    let applied = switch_on(&program, &script, &Names::new()).expect("switched on");
    std::thread::sleep(Duration::from_millis(20));
    let held = game.health();
    std::thread::sleep(Duration::from_millis(60));
    assert_eq!(game.health(), held);
    switch_off(&program, &script, &Names::new(), &applied).expect("switched off");
    std::thread::sleep(Duration::from_millis(60));
    assert!(game.health() < held);
}

#[test]
fn a_program_is_followed_from_a_place_on_and_runs_on_afterwards()
{
    let game = Game::begin();
    let program = game.open(Access::Change);
    let options = WatchOptions { place: game.health, length: 4, purpose: Use::Write, most_time: Duration::from_secs(10) };
    let hits = watch(&program, &options, &AtomicBool::new(false), &|hits| return !hits.is_empty()).expect("watched");
    let main = program.modules().first().expect("the program").clone();
    let is_of_game = |at: u64| return main.holds(at);
    let mut options = TraceOptions { place: hits[0].at, most_steps: 12, goes_into_calls: true, most_time: Duration::from_secs(10), is_of_game: &is_of_game };
    let followed = trace(&program, &options, &AtomicBool::new(false)).expect("followed");
    assert_eq!(followed.steps[0].at, hits[0].at);
    assert!(followed.steps[0].text.starts_with("lock "), "{:?}", followed.steps[0]);
    assert!(followed.steps.len() > 1 && followed.steps.iter().all(|step| return main.holds(step.at)), "{followed:#x?}");
    let behind = followed.steps[0].at + u64::try_from(instructions_length(&program, hits[0].at)).expect("short");
    assert_eq!(followed.steps[1].at, behind, "{followed:#x?}");

    // To the end of its function, with everything that it calls left out.
    options.goes_into_calls = false;
    options.most_steps = 5_000;
    let whole = trace(&program, &options, &AtomicBool::new(false)).expect("followed");
    assert!(whole.steps.iter().all(|step| return step.depth == 0), "{whole:#x?}");
    assert_eq!(whole.end, End::Returned, "{whole:#x?}");

    let after = game.health();
    std::thread::sleep(Duration::from_millis(60));
    assert!(game.health() < after, "it still runs");
    options.place = main.base + 0x1000;
    options.most_time = Duration::from_millis(100);
    assert_eq!(trace(&program, &options, &AtomicBool::new(false)).expect("waited").end, End::NeverThere);
    let after = game.health();
    std::thread::sleep(Duration::from_millis(60));
    assert!(game.health() < after, "it still runs");
}

#[test]
fn a_program_stands_still_until_it_is_let_go()
{
    let game = Game::begin();
    let program = game.open(Access::Change);
    let falls = || {
        let before = game.health();
        std::thread::sleep(Duration::from_millis(60));
        return game.health() < before;
    };
    assert!(falls() && !is_paused(&program) && !resume(&program));
    pause(&program).expect("it stops");
    assert!(is_paused(&program) && !falls());
    assert!(pause(&program).expect_err("it stands already").contains("already"));
    drop(StandStill::of(&program).expect("it stands already"));
    assert!(is_paused(&program), "who stopped it lets it go on, and nobody else");
    assert!(resume(&program) && falls());
    let still = StandStill::of(&program).expect("it stops");
    assert!(!falls());
    drop(still);
    assert!(falls());
}

fn instructions_length(program: &RunningProgram, at: u64) -> usize
{
    let bytes = program.bytes(at, 16).expect("read");
    return sa_mod_manager_machine_code::reading::instructions(&bytes, at, program.width(), 1)[0].bytes.len();
}

#[test]
fn memory_is_reserved_where_a_jump_reaches_it()
{
    let game = Game::begin();
    let program = game.open(Access::Change);
    let base = program.modules().first().expect("the program").base;
    let at = program.reserve(Some(base), 0x2000).expect("reserved");
    assert!(at.abs_diff(base) < 0x7FFF_0000, "{at:#x} and {base:#x}");
    program.write(at, &[1, 2, 3]).expect("written");
    program.release(at).expect("released");
    assert!(program.bytes(at, 3).is_none());
    assert!(program.release(at).is_err());
}

#[test]
fn a_place_that_the_processor_cannot_watch_is_refused()
{
    let game = Game::begin();
    let program = game.open(Access::Read);
    let look = |place: u64, length: u32| {
        let options = WatchOptions { place, length, purpose: Use::Write, most_time: Duration::ZERO };
        return watch(&program, &options, &AtomicBool::new(false), &|_| return true).expect_err("refused");
    };
    assert!(look(game.health + 1, 4).contains("no multiple"));
    assert!(look(game.health, 3).contains("1, 2, 4 or 8"));
}
