use super::*;

/// Three saves with money at 0x40, the hour in one byte at 0x51 and a place on the map at 0x64, in noise that differs.
fn saves() -> [Vec<u8>; 3]
{
    let save = |seed: usize, money: i32, hour: u8, east: f32| {
        let mut save: Vec<u8> = (0..400).map(|index: usize| return u8::try_from((index * (index + seed * 31) + seed * 7) % 253).expect("small")).collect();
        save[0x40..0x44].copy_from_slice(&money.to_le_bytes());
        save[0x51] = hour;
        save[0x64..0x68].copy_from_slice(&east.to_le_bytes());
        return save;
    };
    return [save(1, 48_594, 21, 2495.3), save(2, 1_200, 7, -1687.25), save(3, 99_000, 8, 12.5)];
}

fn found(wishes: &[&str]) -> Vec<(u64, NumberKind)>
{
    let saves = saves();
    let files: Vec<&[u8]> = saves.iter().map(Vec::as_slice).take(wishes.len()).collect();
    return follow(&files, wishes, None, 50).expect("followed").iter().map(|one| return (one.at, one.kind)).collect();
}

#[test]
fn two_saves_are_enough_for_a_value_that_is_shown()
{
    assert_eq!(found(&["48594", "1200"]), [(0x40, NumberKind::I32)]);
    assert_eq!(found(&["2495.3", "-1687.25"]), [(0x64, NumberKind::F32)]);
    assert_eq!(found(&["21", "7", "8"]).first(), Some(&(0x51, NumberKind::U8)));
    assert_eq!(found(&["48594", "down", "up:97800"]), [(0x40, NumberKind::I32)]);
    assert!(found(&["unknown", "down", ">90000"]).contains(&(0x40, NumberKind::I32)), "among others");
    assert_eq!(found(&["48594", "1201"]), []);
}

#[test]
fn money_that_is_kept_in_cents_is_found_by_its_dollars()
{
    let mut saves = saves();
    saves[0][0x80..0x84].copy_from_slice(&62_950_i32.to_be_bytes());
    saves[1][0x80..0x84].copy_from_slice(&1_005_i32.to_be_bytes());
    let files = [saves[0].as_slice(), &saves[1]];
    let found = follow(&files, &["629.50", "10.05"], None, 5).expect("followed");
    assert_eq!((found.len(), found[0].at, found[0].endian, found[0].factor), (1, 0x80, Endian::Big, 100));
    assert_eq!(found[0].values, ["62950", "1005"]);
}

#[test]
fn a_place_can_be_counted_from_the_end()
{
    let [mut one, mut other, _] = saves();
    other.splice(10..10, [1, 2, 3]);
    let place = one.len() - 20;
    one[place..place + 4].copy_from_slice(&777_777_i32.to_le_bytes());
    let place = other.len() - 20;
    other[place..place + 4].copy_from_slice(&888_888_i32.to_le_bytes());
    let found = follow(&[&one, &other], &["777777", "888888"], None, 5).expect("followed");
    assert_eq!((found.len(), found[0].at, found[0].is_from_end), (1, 380, true));
}

/// The parts before and behind it have another length in each save, so it stands elsewhere. The save keeps that part
/// twice, and the number stands by chance at another place as well.
#[test]
fn a_value_that_moved_is_known_by_what_stands_around_it()
{
    let block = |money: i32, seed: usize| {
        let mut block: Vec<u8> = (0..160).map(|index: usize| return u8::try_from(index * index % 251).expect("small")).collect();
        // Something changes everywhere in a save.
        block.iter_mut().step_by(7).for_each(|byte| *byte = u8::try_from(seed * 40 % 251).expect("small"));
        block.splice(80..84, money.to_le_bytes());
        return block;
    };
    let save = |money: i32, seed: usize, length: usize| {
        let before: Vec<u8> = (0..length).map(|index| return u8::try_from((index * 13 + seed * 97) % 241).expect("small")).collect();
        let chance = [money.to_le_bytes().as_slice(), &[0; 90]].concat();
        return [before.as_slice(), &chance, &block(money, seed), &[0; 200], &block(money, seed), &vec![0; seed * 50]].concat();
    };
    let (one, other) = (save(48_594, 1, 500), save(1198, 2, 397));
    let found = follow(&[&one, &other], &["48594", "1198"], None, 9).expect("followed");
    let first = 500 + 94 + 80;
    let second = first + 160 + 200;
    assert_eq!(found.iter().map(|one| return one.places.clone()).collect::<Vec<_>>(), [vec![first, first - 103], vec![second, second - 103]]);
    assert_eq!(found[0].values, ["48594", "1198"]);
    // Whether it went down cannot be told where the place is not known.
    assert_eq!(follow(&[&one, &other], &["48594", "down:47396"], None, 9).expect("followed"), []);
}

#[test]
fn only_one_kind_can_be_asked_for_and_nonsense_is_refused()
{
    let saves = saves();
    let files = [saves[0].as_slice(), &saves[1]];
    let as_short = follow(&files, &["48594", "1200"], Some((NumberKind::U16, Endian::Little)), 5).expect("followed");
    assert_eq!((as_short.len(), as_short[0].at, as_short[0].kind), (1, 0x40, NumberKind::U16));
    for (wishes, why) in [(&["up", "5"][..], "none before it"), (&["unknown", "unknown"], "nothing is known"), (&["5"], "two files"), (&["five", "6"], "five")]
    {
        let given = files.get(..wishes.len()).unwrap_or(&files);
        assert!(follow(given, wishes, None, 5).expect_err(why).contains(why), "{wishes:?}");
    }
    assert_eq!(follow(&[&[1, 2], &[3]], &["1", "3"], None, 5).expect("short files").len(), 1);
}
