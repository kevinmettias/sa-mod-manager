use super::*;
use crate::made_up::MadeUp;
use sa_mod_manager_machine_code::Width;

const HEAP: u64 = 0x100_0000;

fn wanted(kind: NumberKind, text: &str) -> Wanted
{
    return Wanted::parse(kind, text).expect(text);
}

fn first(game: &MadeUp, kind: NumberKind, condition: &Condition) -> Scan
{
    return Scan::first(game, Sought::Number(kind), condition, &Area::default(), &Progress::default()).expect("a scan");
}

fn left(scan: &Scan) -> Vec<u64>
{
    return scan.places(100).iter().map(|place| return place.at).collect();
}

#[test]
fn a_known_value_is_followed_until_one_place_is_left()
{
    let game = MadeUp::game(Width::Bits32);
    for at in [0x10, 0x20, 0x3000]
    {
        game.put(HEAP + at, &100_i32.to_le_bytes());
    }
    game.put(HEAP + 0x41, &100_i32.to_le_bytes());
    let kind = NumberKind::I32;
    let mut scan = first(&game, kind, &Condition::Is(wanted(kind, "100")));
    assert_eq!(left(&scan), [HEAP + 0x10, HEAP + 0x20, HEAP + 0x3000], "one that is not aligned is left out");
    game.put(HEAP + 0x20, &95_i32.to_le_bytes());
    scan.again(&game, &Condition::Is(wanted(kind, "95")), &Progress::default()).expect("again");
    assert_eq!(left(&scan), [HEAP + 0x20]);
    assert_eq!(scan.count(), 1);
    let everywhere = Area { alignment: Some(1), ..Area::default() };
    let scan = Scan::first(&game, Sought::Number(kind), &Condition::Is(wanted(kind, "100")), &everywhere, &Progress::default()).expect("a scan");
    assert_eq!(left(&scan), [HEAP + 0x10, HEAP + 0x41, HEAP + 0x3000]);
}

#[test]
fn a_value_nobody_knows_is_found_by_how_it_changes()
{
    let game = MadeUp::game(Width::Bits32);
    game.put(HEAP + 0x100, &7.25_f32.to_le_bytes());
    let mut scan = first(&game, NumberKind::F32, &Condition::Unknown);
    assert!(scan.is_everything());
    assert_eq!(scan.count(), 0x5000 / 4);
    game.put(HEAP + 0x100, &6.5_f32.to_le_bytes());
    game.put(HEAP + 0x200, &1.0_f32.to_le_bytes());
    scan.again(&game, &Condition::Changed, &Progress::default()).expect("again");
    assert_eq!(left(&scan), [HEAP + 0x100, HEAP + 0x200]);
    game.put(HEAP + 0x100, &6.0_f32.to_le_bytes());
    scan.again(&game, &Condition::DecreasedBy(wanted(NumberKind::F32, "0.5")), &Progress::default()).expect("again");
    assert_eq!(left(&scan), [HEAP + 0x100]);
    scan.again(&game, &Condition::Unchanged, &Progress::default()).expect("again");
    assert_eq!(left(&scan), [HEAP + 0x100]);
    assert!(scan.again(&game, &Condition::Unknown, &Progress::default()).is_err());
}

#[test]
fn a_real_number_is_found_by_what_is_shown_of_it()
{
    let game = MadeUp::game(Width::Bits32);
    game.put(HEAP, &1.4567_f32.to_le_bytes());
    game.put(HEAP + 4, &f32::NAN.to_le_bytes());
    let kind = NumberKind::F32;
    let found = |condition: Condition| return left(&first(&game, kind, &condition));
    assert_eq!(found(Condition::Is(wanted(kind, "1.46"))), [HEAP]);
    assert_eq!(found(Condition::Is(wanted(kind, "1"))), [HEAP]);
    assert_eq!(found(Condition::Is(wanted(kind, "1.5"))), [HEAP]);
    assert_eq!(found(Condition::Is(wanted(kind, "1.40"))), [] as [u64; 0]);
    assert_eq!(found(Condition::Between(wanted(kind, "1.45"), wanted(kind, "1.46"))), [HEAP]);
    assert_eq!(found(Condition::Above(wanted(kind, "1"))), [HEAP]);
    assert_eq!(found(Condition::IsNot(wanted(kind, "0"))), [HEAP], "what is no number is no value");
}

#[test]
fn every_condition_keeps_what_it_says()
{
    let game = MadeUp::game(Width::Bits64);
    let kind = NumberKind::U16;
    let set = |numbers: [u16; 4]| game.put(HEAP, &numbers.map(u16::to_le_bytes).concat());
    let cases = [
        (Condition::Increased, vec![0]),
        (Condition::Decreased, vec![2]),
        (Condition::Changed, vec![0, 2]),
        (Condition::IncreasedBy(wanted(kind, "5")), vec![0]),
        (Condition::DecreasedBy(wanted(kind, "30")), vec![2]),
        (Condition::Below(wanted(kind, "10")), vec![2]),
        (Condition::Unchanged, vec![1, 3]),
    ];
    for (condition, kept) in cases
    {
        set([10, 20, 30, 40]);
        let area = Area { range: HEAP..HEAP + 8, ..Area::default() };
        let mut scan = Scan::first(&game, Sought::Number(kind), &Condition::Unknown, &area, &Progress::default()).expect("a scan");
        set([15, 20, 0, 40]);
        scan.again(&game, &condition, &Progress::default()).expect("again");
        let kept: Vec<u64> = kept.iter().map(|index: &u64| return HEAP + index * 2).collect();
        assert_eq!(left(&scan), kept, "{condition:?}");
    }
}

#[test]
fn a_text_is_found_and_its_places_are_followed()
{
    let game = MadeUp::game(Width::Bits32);
    game.put(HEAP + 3, b"Grove Street");
    game.put(HEAP + 0x203, b"Grove Street");
    let pattern = BytePattern::exact(b"Grove");
    let mut scan = Scan::first(&game, Sought::Pattern(pattern), &Condition::Unknown, &Area::default(), &Progress::default()).expect("a scan");
    assert_eq!(left(&scan), [HEAP + 3, HEAP + 0x203]);
    game.put(HEAP + 3, b"grove");
    scan.again(&game, &Condition::Unchanged, &Progress::default()).expect("again");
    assert_eq!(left(&scan), [HEAP + 0x203]);
}

#[test]
fn a_scan_goes_on_from_a_file()
{
    let game = MadeUp::game(Width::Bits32);
    game.put(HEAP + 8, &3_u8.to_le_bytes());
    let kind = NumberKind::U8;
    let everything = first(&game, kind, &Condition::Unknown);
    let mut again = Scan::from_bytes(&everything.to_bytes()).expect("read back");
    assert_eq!(again.count(), everything.count());
    game.put(HEAP + 8, &4_u8.to_le_bytes());
    again.again(&game, &Condition::Increased, &Progress::default()).expect("again");
    let listed = Scan::from_bytes(&again.to_bytes()).expect("read back");
    assert_eq!(listed.places(9), [Candidate { at: HEAP + 8, before: [4, 0, 0, 0, 0, 0, 0, 0] }]);
    assert!(Scan::from_bytes(b"something else").is_err());
    let bytes = again.to_bytes();
    assert!(Scan::from_bytes(&bytes[..bytes.len() - 1]).is_err());
}

#[test]
fn a_scan_that_makes_no_sense_or_is_stopped_says_so()
{
    let game = MadeUp::game(Width::Bits32);
    let look = |kind, condition: &Condition, progress: &Progress| {
        return Scan::first(&game, Sought::Number(kind), condition, &Area::default(), progress).expect_err("refused");
    };
    assert!(look(NumberKind::I32, &Condition::Changed, &Progress::default()).contains("nothing to compare"));
    assert!(look(NumberKind::U24, &Condition::Is(wanted(NumberKind::U24, "1")), &Progress::default()).contains("1, 2, 4 or 8"));
    let stopped = Progress { is_cancelled: AtomicBool::new(true), ..Progress::default() };
    assert!(look(NumberKind::I32, &Condition::Unknown, &stopped).contains("stopped"));
}

#[test]
fn a_condition_is_read_as_people_write_it()
{
    let kind = NumberKind::I32;
    let read = |text: &str| return Condition::parse(kind, text);
    let number = |text: &str| return wanted(kind, text);
    assert_eq!(read(" 100 "), Ok(Condition::Is(number("100"))));
    assert_eq!(read("!=100"), Ok(Condition::IsNot(number("100"))));
    assert_eq!(read("> 5"), Ok(Condition::Above(number("5"))));
    assert_eq!(read("<-5"), Ok(Condition::Below(number("-5"))));
    assert_eq!(read("-10..20"), Ok(Condition::Between(number("-10"), number("20"))));
    assert_eq!(read("up:5"), Ok(Condition::IncreasedBy(number("5"))));
    assert_eq!(read("down:5"), Ok(Condition::DecreasedBy(number("5"))));
    assert_eq!(
        [read("unknown"), read("changed"), read("same"), read("up"), read("down")],
        [Ok(Condition::Unknown), Ok(Condition::Changed), Ok(Condition::Unchanged), Ok(Condition::Increased), Ok(Condition::Decreased)]
    );
    assert!(read("many").is_err());
    assert!(read("5..").is_err());
}
