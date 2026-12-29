//! The progress table on synthetic saves in the real framing. The offsets are
//! written out here on purpose: they are the contract with the package data.

mod best_results;
mod characters;
mod director;
mod feats;
mod fixture;
mod homes;
mod marked_items;
mod pastimes;
mod saved_results;
mod weapons;
mod whereabouts;

use self::fixture::Fixture;
use super::*;
use crate::HEADER_SIZE;

const COMPLETION_RECORD: usize = 24;

const LIST_AT: usize = 0x18;
const LIST_COUNT: usize = 0x1c;
const RANDOM_EVENTS_DONE: usize = 0x20;
const BRIDGES_DONE: usize = 0x24;
const COUNTERS: usize = 0x30;
const COUNTS: usize = 0x90;

/// Section starts, in table order, with their item counts.
const MISSIONS: Section = Section { index: 0, at: 0x100, count: 69 };
const HOBBIES: Section = Section { index: 1, at: 0x778, count: 42 };
const STRANGERS: Section = Section { index: 2, at: 0xb68, count: 20 };
const RANDOM_EVENTS: Section = Section { index: 3, at: 0xd48, count: 60 };
const MISCELLANEOUS: Section = Section { index: 4, at: 0x12e8, count: 12 };
const FRIENDS: Section = Section { index: 5, at: 0x1408, count: 4 };
const OPTIONAL_STRANGERS: Section = Section { index: 6, at: 0x1468, count: 33 };
const OPTIONAL_ACTIVITIES: Section = Section { index: 7, at: 0x1780, count: 13 };
const LETTER_SCRAPS: Section = Section { index: 8, at: 0x18b8, count: 50 };
const SPACESHIP_PARTS: Section = Section { index: 9, at: 0x18ea, count: 50 };
const EPSILON_TRACTS: Section = Section { index: 10, at: 0x191c, count: 10 };
const NUCLEAR_WASTE: Section = Section { index: 11, at: 0x1926, count: 30 };
const SUBMARINE_PIECES: Section = Section { index: 12, at: 0x1944, count: 30 };
const STUNT_JUMPS_FOUND: Section = Section { index: 13, at: 0x1962, count: 50 };
const STUNT_JUMPS_COMPLETED: Section = Section { index: 14, at: 0x1994, count: 50 };
const BRIDGES: Section = Section { index: 15, at: 0x19c6, count: 53 };
const KNIFE_FLIGHTS: Section = Section { index: 16, at: 0x19fb, count: 15 };
const WILDLIFE: Section = Section { index: 17, at: 0x1a0a, count: 20 };
const MOSAICS: Section = Section { index: 18, at: 0x1a1e, count: 50 };
const TABLE_END: usize = 0x3ae8;

struct Section
{
    index: usize,
    at: usize,
    count: usize,
}

/// A save with its table, split where the table's own offsets start.
struct Table
{
    save: Vec<u8>,
    origin: usize,
}

impl Table
{
    fn of(save: Vec<u8>) -> Self
    {
        let length = save.len();
        let save = append_progress_table(save, false);
        let origin = length + TABLE_MARKER.len();
        assert_eq!(save.get(length..origin), Some(TABLE_MARKER.as_slice()));
        return Self { save, origin };
    }

    fn u32(&self, offset: usize) -> u32
    {
        return read_u32_be(&self.save, self.origin + offset).expect("table word");
    }

    fn i32(&self, offset: usize) -> i32
    {
        return self.u32(offset).cast_signed();
    }

    fn count(&self, section: &Section) -> usize
    {
        return usize::try_from(self.u32(COUNTS + section.index * 4)).expect("count");
    }

    /// The done items of a completion section, by label.
    fn done_labels(&self, section: &Section) -> Vec<String>
    {
        assert_eq!(self.count(section), section.count);
        let mut done = Vec::new();
        for index in 0..section.count
        {
            let record = self.origin + section.at + index * COMPLETION_RECORD;
            let state = read_u32_be(&self.save, record + LABEL_SIZE).expect("state");
            let flag_at = read_u32_be(&self.save, record + LABEL_SIZE + 4).expect("flag offset");
            let flag_at = usize::try_from(flag_at).expect("flag offset");
            assert_eq!(read_u32_be(&self.save, flag_at), Some(state));
            if state == 1
            {
                done.push(read_label(&self.save, record).expect("label"));
            }
        }
        return done;
    }

    /// The positions of the done items of a flag section.
    fn done_flags(&self, section: &Section) -> Vec<usize>
    {
        assert_eq!(self.count(section), section.count);
        let start = self.origin + section.at;
        let flags = self.save.get(start..start + section.count).expect("flags");
        return flags
            .iter()
            .enumerate()
            .filter(|(_, flag)| return **flag == 1)
            .map(|(index, _)| return index)
            .collect();
    }
}

#[test]
fn every_section_reads_its_own_items_by_name()
{
    let fixture = Fixture {
        done: vec![
            "M_ARM1", "ASS5", "SC_MG_OFF1", "SC_RC_TON5", "RE8A", "RE69", "SC_MSC_STJ",
            "SC_FR_STR", "SC_RC_HUN2", "SC_MSC_STK",
        ],
        ..Fixture::default()
    };
    let table = Table::of(fixture.save());
    assert_eq!(table.done_labels(&MISSIONS), ["M_ARM1", "ASS5"]);
    assert_eq!(table.done_labels(&HOBBIES), ["SC_MG_OFF1"]);
    assert_eq!(table.done_labels(&STRANGERS), ["SC_RC_TON5"]);
    assert_eq!(table.done_labels(&RANDOM_EVENTS), ["RE8A", "RE69"]);
    assert_eq!(table.done_labels(&MISCELLANEOUS), ["SC_MSC_STJ"]);
    assert_eq!(table.done_labels(&FRIENDS), ["SC_FR_STR"]);
    assert_eq!(table.done_labels(&OPTIONAL_STRANGERS), ["SC_RC_HUN2"]);
    assert_eq!(table.done_labels(&OPTIONAL_ACTIVITIES), ["SC_MSC_STK"]);
    assert_eq!(table.i32(RANDOM_EVENTS_DONE), 2);
    assert_eq!(table.save.len(), table.origin + TABLE_END);
}

#[test]
fn packed_collectibles_split_across_the_stat_words()
{
    let fixture = Fixture {
        wide_stats: vec![
            // Scrap 45, spaceship part 0 (flag 755) and part 13 (flag 768).
            ("SP_PSTAT_BOOL0", (1 << 45) | (1 << 50) | (1 << 63)),
            // Part 14 (flag 769), tract 0 (805), waste 0 and 17 (815, 832).
            ("SP_PSTAT_BOOL1", 1 | (1 << 36) | (1 << 46) | (1 << 63)),
            // Waste 18 and 29 (833, 844), submarine pieces 0 and 29 (845, 874).
            ("SP_PSTAT_BOOL2", 1 | (1 << 11) | (1 << 12) | (1 << 41)),
            ("USJS_FOUND_MASK", 0x6000_0000_0004),
            ("USJS_COMPLETED_MASK", 0b100),
        ],
        ..Fixture::default()
    };
    let table = Table::of(fixture.save());
    assert_eq!(table.done_flags(&LETTER_SCRAPS), [45]);
    assert_eq!(table.done_flags(&SPACESHIP_PARTS), [0, 13, 14]);
    assert_eq!(table.done_flags(&EPSILON_TRACTS), [0]);
    assert_eq!(table.done_flags(&NUCLEAR_WASTE), [0, 17, 18, 29]);
    assert_eq!(table.done_flags(&SUBMARINE_PIECES), [0, 29]);
    assert_eq!(table.done_flags(&STUNT_JUMPS_FOUND), [2, 45, 46]);
    assert_eq!(table.done_flags(&STUNT_JUMPS_COMPLETED), [2]);
}

#[test]
fn bridge_words_separate_bridges_from_knife_flights()
{
    let fixture = Fixture {
        // Bridges 0 and 31, then knife flight bit 33 and bridge bit 37, then
        // bridge bits 64 and 69 with bit 66, which no flight sets.
        bridges: [1 | i32::MIN, (1 << 1) | (1 << 5), 1 | (1 << 2) | (1 << 5)],
        wildlife: 0b1_0100,
        mosaics: [1, 1 << 17],
        ..Fixture::default()
    };
    let table = Table::of(fixture.save());
    assert_eq!(table.done_flags(&KNIFE_FLIGHTS), [0]);
    assert_eq!(table.done_flags(&BRIDGES), [0, 31, 33, 49, 52]);
    // The game's own count includes any set bit that is not a knife flight.
    assert_eq!(table.i32(BRIDGES_DONE), 6);
    // Bit 2 is a state flag, not an animal; bit 4 is the first animal.
    assert_eq!(table.done_flags(&WILDLIFE), [0]);
    assert_eq!(table.done_flags(&MOSAICS), [0, 49]);
}

#[test]
fn numbers_are_read_and_the_checksum_is_verified()
{
    let fixture = Fixture {
        int_stats: vec![("NUM_MISSIONS_COMPLETED", 34), ("SP_KNIFE_FLIGHTS_COUNT", 1)],
        wide_stats: vec![("PLAYING_TIME", 89_347_970)],
        ..Fixture::default()
    };
    let save = fixture.save();
    let table = Table::of(save.clone());
    assert_eq!(table.u32(0), 1);
    assert_eq!(usize::try_from(table.u32(4)), Ok(TABLE_MARKER.len() + TABLE_END));
    assert_eq!(table.u32(8), table.u32(0xc));
    assert_eq!(f32::from_bits(table.u32(0x10)).to_bits(), 12.5f32.to_bits());
    assert_eq!(table.i32(0x14), 0);
    assert_eq!(table.i32(COUNTERS), 34);
    assert_eq!(table.i32(COUNTERS + 4), -1);
    assert_eq!(table.i32(COUNTERS + 18 * 4), 1);
    assert_eq!(table.i32(COUNTERS + 19 * 4), 89_347, "the seconds played");
    let without = Table::of(Fixture { wide_stats: Vec::new(), ..Fixture::default() }.save());
    assert_eq!(without.i32(COUNTERS + 19 * 4), -1);
    let mut damaged = save;
    *damaged.get_mut(HEADER_SIZE + 0x20).expect("data byte") ^= 0xff;
    let table = Table::of(damaged);
    assert_eq!(table.u32(0), 1);
    assert_ne!(table.u32(8), table.u32(0xc));
}

#[test]
fn the_list_offset_points_at_the_first_entry()
{
    let table = Table::of(Fixture::default().save());
    let first = i64::try_from(table.origin).expect("origin") + i64::from(table.i32(LIST_AT));
    let first = usize::try_from(first).expect("list offset");
    assert_eq!(read_label(&table.save, first).as_deref(), Some("M_ARM1"));
    assert_eq!(table.u32(LIST_COUNT), 256);
}

#[test]
fn an_unrecorded_section_has_no_items_instead_of_missing_ones()
{
    let fixture = Fixture {
        wide_stats: vec![("SP_PSTAT_BOOL0", 1)],
        skipped_label: Some("SC_MG_TENN"),
        ..Fixture::default()
    };
    let table = Table::of(fixture.save());
    assert_eq!(table.done_flags(&LETTER_SCRAPS), [0]);
    // Spaceship parts need the second word, which this save does not hold.
    assert_eq!(table.count(&SPACESHIP_PARTS), 0);
    assert_eq!(table.count(&STUNT_JUMPS_COMPLETED), 0);
    assert_eq!(table.count(&HOBBIES), 0);
    assert_eq!(table.count(&MISSIONS), 69);
    assert_eq!(table.save.len(), table.origin + TABLE_END);
}

#[test]
fn an_unreadable_container_keeps_the_save_and_records_nothing()
{
    let mut save = vec![0u8; HEADER_SIZE];
    save.extend_from_slice(b"PSIN0123456789ab");
    let table = Table::of(save.clone());
    assert_eq!(table.save.get(..save.len()), Some(save.as_slice()));
    assert_eq!(table.u32(0), 0);
    assert_eq!(table.i32(RANDOM_EVENTS_DONE), -1);
    for index in 0..19
    {
        assert_eq!(table.u32(COUNTS + index * 4), 0);
    }
    assert_eq!(table.save.len(), table.origin + TABLE_END);
}

/// Every section total and the container checksum against the game's own
/// counters, on real saves. Reads the folder and install root named by the
/// same variables as the host's real-data tests.
#[test]
fn real_saves_agree_with_the_games_own_counters()
{
    let saves = std::env::var_os("SA_MOD_MANAGER_REAL_GTA_V_SAVES");
    let root = std::env::var_os("SA_MOD_MANAGER_REAL_GTA_V_ROOT");
    let (Some(saves), Some(root)) = (saves, root) else
    {
        eprintln!(
            "gta_v progress: skipped (set SA_MOD_MANAGER_REAL_GTA_V_SAVES and SA_MOD_MANAGER_REAL_GTA_V_ROOT)"
        );
        return;
    };
    let codecs = crate::GtaVCodecs::new();
    let mut checked = 0usize;
    for entry in std::fs::read_dir(saves).expect("save folder").flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("SGTA5") || name.ends_with(".bak")
        {
            continue;
        }
        let bytes = std::fs::read(entry.path()).expect("save");
        let decoded = codecs
            .decrypt_save(std::path::Path::new(&root), &bytes)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        let table = Table { origin: bytes.len() + TABLE_MARKER.len(), save: decoded };
        assert_eq!(table.u32(0), 1, "{name}: container");
        assert_eq!(table.u32(8), table.u32(0xc), "{name}: checksum");
        let counter = |index: usize| {
            return usize::try_from(table.i32(COUNTERS + index * 4)).expect("counter");
        };
        assert_eq!(table.done_labels(&MISSIONS).len(), counter(0), "{name}: missions");
        assert_eq!(counter(1), MISSIONS.count, "{name}: missions available");
        assert_eq!(table.done_labels(&HOBBIES).len(), counter(2), "{name}: hobbies");
        assert_eq!(counter(3), HOBBIES.count, "{name}: hobbies available");
        assert_eq!(table.done_labels(&STRANGERS).len(), counter(4), "{name}: strangers");
        assert_eq!(counter(5), STRANGERS.count, "{name}: strangers available");
        let events = table.done_labels(&RANDOM_EVENTS).len();
        assert_eq!(events.min(counter(7)), counter(6), "{name}: random events");
        let miscellaneous =
            table.done_labels(&MISCELLANEOUS).len() + table.done_labels(&FRIENDS).len();
        assert_eq!(miscellaneous, counter(8), "{name}: miscellaneous");
        assert_eq!(counter(9), MISCELLANEOUS.count + FRIENDS.count, "{name}: miscellaneous");
        for (section, index) in [
            (&LETTER_SCRAPS, 10),
            (&SPACESHIP_PARTS, 11),
            (&EPSILON_TRACTS, 12),
            (&NUCLEAR_WASTE, 13),
            (&SUBMARINE_PIECES, 14),
            (&STUNT_JUMPS_FOUND, 15),
            (&STUNT_JUMPS_COMPLETED, 16),
            (&BRIDGES, 17),
            (&KNIFE_FLIGHTS, 18),
        ]
        {
            assert_eq!(table.done_flags(section).len(), counter(index), "{name}: counter {index}");
        }
        checked += 1;
        println!(
            "{name}: total {} missions {} hobbies {} strangers {} events {events} bridges {:?}",
            f32::from_bits(table.u32(0x10)),
            counter(0),
            counter(2),
            counter(4),
            table.done_flags(&BRIDGES),
        );
    }
    assert!(checked > 0, "no GTA V saves checked");
}
