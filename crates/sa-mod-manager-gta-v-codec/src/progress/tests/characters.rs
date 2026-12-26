//! Changing cash, skills and armour: decode, change the table, encode, decode.

use super::fixture::Fixture;
use super::saved_results::SavedResults;
use crate::jooat::stat_hash;
use crate::{
    GtaVCodecs, HEADER_SIZE, TABLE_MARKER, decrypt_save_with_key, encrypt_save_with_key,
    read_u32_be, was_encrypted,
};

/// Where the table keeps the values, and how many there are: ten a character.
const VALUES_AT: usize = 0x2c80;
const VALUES: usize = 30;
const COUNT_AT: usize = 0x90 + 27 * 4;

/// Places of one character's values, in table order.
const CASH: usize = 0;
const SPECIAL: usize = 1;
const STAMINA: usize = 2;
const STRENGTH: usize = 3;
const FLYING: usize = 6;
const SHOOTING: usize = 7;
const ARMOUR: usize = 9;
const FRANKLIN: usize = 10;
const TREVOR: usize = 20;

const KEY: [u8; 32] = *b"a made-up key for a made-up save";

/// What the game counts for one character, all of it nothing yet.
const COUNTED: [&str; 7] = [
    "UNARMED_HITS", "NUMBER_NEAR_MISS", "PLANE_LANDINGS", "HITS_MISSION", "HITS_PEDS_VEHICLES",
    "KILLS_STEALTH", "STAMINA_MAXED",
];
const TIMED: [&str; 5] = [
    "TIME_SWIMMING", "TIME_DRIVING_BICYCLE", "TIME_UNDERWATER", "TIME_DRIVING_PLANE",
    "TIME_DRIVING_HELI",
];

fn own(character: usize, name: &str) -> &'static str
{
    return Box::leak(format!("SP{character}_{name}").into_boxed_str());
}

/// A save at the start of the game, where Franklin ran, swam and fought, and
/// Trevor flew.
fn fixture() -> Fixture
{
    let mut fixture = Fixture {
        results: Some(SavedResults {
            lessons: vec![(2, "PSC_Takeoff", 3), (2, "PSC_loopTheLoop", 3), (2, "PSC_Inverted", 2)],
            rounds: vec![(1, 0, 3), (1, 18, 1)],
            armour: [30, 0, 0],
            points: vec![(1, 1, 3)],
            ..SavedResults::default()
        }),
        ..Fixture::default()
    };
    let start = [
        [38, 56, 47, 21, 22, 54, 31, 79, 81],
        [500, 76, 63, 52, 46, 71, 19, 28, 21],
        [0, 56, 23, 79, 28, 31, 100, 69, 49],
    ];
    let stored = [
        "TOTAL_CASH", "SPECIAL_ABILITY_UNLOCKED", "STAMINA", "STRENGTH", "LUNG_CAPACITY",
        "WHEELIE_ABILITY", "FLYING_ABILITY", "SHOOTING_ABILITY", "STEALTH_ABILITY",
    ];
    for (character, values) in start.iter().enumerate()
    {
        fixture.int_stats.extend(
            stored.iter().zip(values).map(|(name, value)| return (own(character, name), *value)),
        );
        for name in COUNTED
        {
            let value = i32::from(character == 1 && name == "UNARMED_HITS") * 70;
            fixture.int_stats.push((own(character, name), value));
        }
        for name in TIMED
        {
            let swam = character == 1 && name == "TIME_SWIMMING";
            fixture.wide_stats.push((own(character, name), if swam { 5 * 60_000 + 59_999 } else { 0 }));
        }
        fixture.wide_stats.push((own(character, "TOTAL_PLAYING_TIME"), 7_200_000));
        let ran = if character == 1 { 800.0 } else { 0.0 };
        fixture.float_stats.push((own(character, "DIST_RUNNING"), ran));
        fixture.float_stats.push((own(character, "DIST_WALK_ST"), 0.0));
    }
    return fixture;
}

fn table_at(decoded: &[u8]) -> usize
{
    let marker = decoded
        .windows(TABLE_MARKER.len())
        .rposition(|window| return window == TABLE_MARKER.as_slice())
        .expect("table");
    return marker + TABLE_MARKER.len();
}

fn values(decoded: &[u8]) -> Vec<i32>
{
    let start = table_at(decoded) + VALUES_AT;
    return (0..VALUES)
        .map(|index| return read_u32_be(decoded, start + index * 4).expect("value").cast_signed())
        .collect();
}

fn with_value(decoded: &[u8], index: usize, value: i32) -> Vec<u8>
{
    let mut changed = decoded.to_vec();
    let at = table_at(decoded) + VALUES_AT + index * 4;
    changed[at..at + 4].copy_from_slice(&value.to_be_bytes());
    return changed;
}

/// The words that differ between two decoded saves of one size, tables left out.
fn changed_words(before: &[u8], after: &[u8]) -> Vec<usize>
{
    assert_eq!(before.len(), after.len());
    let end = table_at(before) - TABLE_MARKER.len();
    return (0..end)
        .step_by(4)
        .filter(|at| return before[*at..*at + 4] != after[*at..*at + 4])
        .collect();
}

fn checksum_is_right(decoded: &[u8]) -> bool
{
    let table = table_at(decoded);
    return read_u32_be(decoded, table) == Some(1)
        && read_u32_be(decoded, table + 8) == read_u32_be(decoded, table + 12);
}

/// The save's file with its body encrypted, as the game writes it.
fn encrypted(plain: &[u8]) -> Vec<u8>
{
    let round_keys = crate::aes::expand_key(&KEY);
    let mut file = plain.to_vec();
    crate::map_body_blocks(&mut file, |block| return crate::aes::encrypt_block(&round_keys, block))
        .expect("encrypts");
    return file;
}

#[test]
fn every_character_has_ten_values_read_by_name()
{
    let decoded = decrypt_save_with_key(&fixture().save(), &KEY).expect("a plain save");
    assert_eq!(read_u32_be(&decoded, table_at(&decoded) + COUNT_AT), Some(30));
    assert_eq!(
        values(&decoded),
        [
            38, 56, 47, 21, 22, 54, 31, 79, 81, 30, 500, 76, 63, 52, 46, 71, 19, 28, 21, 0, 0, 56,
            23, 79, 28, 31, 100, 69, 49, 0,
        ]
    );
    let bare = decrypt_save_with_key(&Fixture::default().save(), &KEY).expect("a plain save");
    assert_eq!(read_u32_be(&bare, table_at(&bare) + COUNT_AT), Some(0));
    assert_eq!(values(&bare), [-1; VALUES]);
}

#[test]
fn an_unchanged_save_gives_its_own_file_back()
{
    let plain = fixture().save();
    let file = encrypted(&plain);
    assert_ne!(plain, file);
    let decoded = decrypt_save_with_key(&file, &KEY).expect("decrypts");
    assert_eq!(was_encrypted(&decoded), Ok(true));
    assert_eq!(encrypt_save_with_key(&decoded, &KEY).expect("encodes"), file);

    let decoded = decrypt_save_with_key(&plain, &KEY).expect("a plain save");
    assert_eq!(was_encrypted(&decoded), Ok(false));
    assert_eq!(encrypt_save_with_key(&decoded, &KEY).expect("encodes"), plain);
}

#[test]
fn a_changed_number_moves_only_its_own_word_and_the_checksum()
{
    let file = encrypted(&fixture().save());
    let decoded = decrypt_save_with_key(&file, &KEY).expect("decrypts");
    for (index, value) in [(CASH, i32::MAX), (TREVOR + SPECIAL, 100), (FRANKLIN + ARMOUR, 100)]
    {
        let changed = with_value(&decoded, index, value);
        let written = encrypt_save_with_key(&changed, &KEY).expect("encodes");
        assert_eq!(written.len(), file.len());
        let again = decrypt_save_with_key(&written, &KEY).expect("decrypts");
        assert!(checksum_is_right(&again));
        assert_eq!(values(&again), values(&changed));
        assert_eq!(changed_words(&decoded, &again).len(), 2, "value {index}");
    }
}

/// The game adds up a start value, what the character did and his points, so
/// the points have to follow the skill.
#[test]
fn a_changed_skill_moves_the_points_the_game_adds_to_it()
{
    let decoded = decrypt_save_with_key(&encrypted(&fixture().save()), &KEY).expect("decrypts");
    // Character, place in the table, the number wanted, the points it takes.
    for (index, value, points) in [
        // 51 + 800 / 175 + 5 minutes of swimming is 60.57.
        (FRANKLIN + STAMINA, 90, 30),
        (FRANKLIN + STAMINA, 40, -20),
        // 49 + 70 / 20 is 52.5.
        (FRANKLIN + STRENGTH, 53, 1),
        // 24 + 3 for the gold round + 1 for the bronze one.
        (FRANKLIN + SHOOTING, 29, 1),
        // 82 + 10 + 5 + 9 is above 100, which the game cuts off.
        (TREVOR + FLYING, 90, -16),
    ]
    {
        let changed = with_value(&decoded, index, value);
        let written = encrypt_save_with_key(&changed, &KEY).expect("encodes");
        let again = decrypt_save_with_key(&written, &KEY).expect("decrypts");
        assert!(checksum_is_right(&again));
        assert_eq!(values(&again), values(&changed));
        let words = changed_words(&decoded, &again);
        assert_eq!(words.len(), 3, "value {index}");
        let held: Vec<i32> = words
            .iter()
            .filter_map(|at| return read_u32_be(&again, *at).map(u32::cast_signed))
            .collect();
        assert!(held.contains(&value) && held.contains(&points), "value {index}: {held:?}");
    }
}

#[test]
fn a_full_skill_notes_when_it_became_full()
{
    let decoded = decrypt_save_with_key(&encrypted(&fixture().save()), &KEY).expect("decrypts");
    let changed = with_value(&decoded, FRANKLIN + STAMINA, 100);
    let written = encrypt_save_with_key(&changed, &KEY).expect("encodes");
    let again = decrypt_save_with_key(&written, &KEY).expect("decrypts");
    let noted: Vec<usize> = changed_words(&decoded, &again)
        .into_iter()
        .filter(|at| return read_u32_be(&again, *at) == Some(7_200_000))
        .collect();
    let at = *noted.first().expect("the time");
    assert_eq!(read_u32_be(&again, at - 4), Some(stat_hash("SP1_STAMINA_MAXED")));
}

#[test]
fn what_a_save_cannot_hold_is_refused()
{
    let decoded = decrypt_save_with_key(&encrypted(&fixture().save()), &KEY).expect("decrypts");
    let refusal = |changed: &[u8]| {
        return encrypt_save_with_key(changed, &KEY).expect_err("refused").to_string();
    };
    assert!(refusal(&with_value(&decoded, STAMINA, 101)).contains("between 0 and 100"));
    assert!(refusal(&with_value(&decoded, CASH, -1)).contains("between 0 and"));

    // A number the table only shows.
    let mut shown = decoded.clone();
    let at = table_at(&decoded) + 0x20;
    shown[at + 3] ^= 1;
    assert!(refusal(&shown).contains("can hold on its own"));

    // A save without the record of what the character did.
    let mut sparse = fixture();
    sparse.float_stats.clear();
    let decoded = decrypt_save_with_key(&sparse.save(), &KEY).expect("a plain save");
    assert!(refusal(&with_value(&decoded, STAMINA, 60)).contains("does not record"));
    assert!(encrypt_save_with_key(&with_value(&decoded, CASH, 60), &KEY).is_ok());

    // A damaged save, and bytes that are no decoded save at all.
    let mut damaged = fixture().save();
    damaged[HEADER_SIZE + 20] ^= 1;
    let decoded = decrypt_save_with_key(&damaged, &KEY).expect("a plain save");
    assert!(refusal(&decoded).contains("damaged"));
    assert!(refusal(&fixture().save()).contains("no table"));
}

/// The same on real saves: the file comes back byte for byte, and each of the
/// thirty values can be changed alone. Reads the folder and install root named
/// by the same variables as the host's real-data tests.
#[test]
fn real_saves_come_back_unchanged_and_take_every_change()
{
    let saves = std::env::var_os("SA_MOD_MANAGER_REAL_GTA_V_SAVES");
    let root = std::env::var_os("SA_MOD_MANAGER_REAL_GTA_V_ROOT");
    let (Some(saves), Some(root)) = (saves, root) else
    {
        eprintln!(
            "gta_v changes: skipped (set SA_MOD_MANAGER_REAL_GTA_V_SAVES and SA_MOD_MANAGER_REAL_GTA_V_ROOT)"
        );
        return;
    };
    let root = std::path::PathBuf::from(root);
    let codecs = GtaVCodecs::new();
    let mut checked = 0usize;
    for entry in std::fs::read_dir(saves).expect("save folder").flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("SGTA5")
        {
            continue;
        }
        let file = std::fs::read(entry.path()).expect("save");
        let decoded = codecs.decrypt_save(&root, &file).unwrap_or_else(|err| panic!("{name}: {err}"));
        assert_eq!(codecs.encrypt_save(&root, &decoded).expect("encodes"), file, "{name}");
        let held = values(&decoded);
        assert!(held.iter().all(|value| return *value >= 0), "{name}");
        // One change through the encryption, the others on the plain body.
        let changed = with_value(&decoded, CASH, 1_234_567);
        let written = codecs.encrypt_save(&root, &changed).expect("encodes");
        let again = codecs.decrypt_save(&root, &written).expect("decrypts");
        assert_eq!(values(&again), values(&changed), "{name}");
        assert_eq!(changed_words(&decoded, &again).len(), 2, "{name}");
        let plain = decoded.get(..file.len()).expect("the save without its table");
        let decoded = codecs.decrypt_save(&root, plain).expect("a plain save");
        for (index, value) in held.iter().enumerate()
        {
            for wanted in [0, 57, 100].into_iter().filter(|wanted| return wanted != value)
            {
                let changed = with_value(&decoded, index, wanted);
                let written = codecs.encrypt_save(&root, &changed)
                    .unwrap_or_else(|err| panic!("{name}, value {index}: {err}"));
                let again = codecs.decrypt_save(&root, &written).expect("a plain save");
                assert!(checksum_is_right(&again), "{name}");
                assert_eq!(values(&again), values(&changed), "{name}, value {index}");
                let words = changed_words(&decoded, &again).len();
                assert!((2..=4).contains(&words), "{name}, value {index}: {words} words");
            }
        }
        checked += 1;
    }
    assert!(checked > 0, "no GTA V saves checked");
    println!("gta_v changes: {checked} real save(s)");
}
