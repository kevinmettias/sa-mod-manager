//! The progress table: a small fixed-layout block the codec appends after the
//! decrypted save, so package data can describe it with plain offsets.
//!
//! Every offset below is counted from the end of [`TABLE_MARKER`]. The full
//! table is documented in `docs/formats/gta-v-save.md` and described by
//! `packages/gta-v/save-layout.toml`; a change to the layout needs a new
//! marker. A section the save does not record has the count 0, and a number it
//! does not record is -1 (or NaN), so nothing unrecorded reads as "not done".
//!
//! A caller changes the table, and `DecodedSave` reads it back when the save is
//! encoded again.

use super::characters::{CHARACTERS, VALUE_COUNT};
use super::director::{ANIMALS, CREW, Director, PLACES as DIRECTOR_PLACES, SPECIAL_ACTORS, STORY_ACTORS};
use super::feats::{Feats, PARACHUTE_JUMPS, PLANE_TRIALS, STOCK_CAR_RACES};
use super::homes::Homes;
use super::items;
use super::objectives::OBJECTIVES;
use super::pastimes::{BAIL_JOBS, Pastimes, SHOPS, VEHICLE_HOME_COUNT};
use super::player_place::Whereabouts;
use super::results::{ResultRecord, Results};
use super::weapons::{AMMUNITION_ITEMS, Carried, WEAPON_ITEMS};
use super::{Completion, CompletionList, LABEL_SIZE, Progress, wide_bit, word_bit};
use crate::HEADER_SIZE;
use crate::pso::Container;

/// Marks the start of the progress table; package data anchors on it.
pub const TABLE_MARKER: &[u8; 16] = b"GTA-V-PROGRESS-8";

/// The container could not be read; every count is 0.
const STATUS_UNREADABLE: u32 = 0;
/// The container was read.
pub(super) const STATUS_READ: u32 = 1;
const NOT_RECORDED: i32 = -1;
/// A label and two words.
pub(super) const RECORD_SIZE: usize = 24;

pub(super) const SIZE_AT: usize = 0x04;
/// The stored and the recomputed container checksum, one word each.
pub(super) const CHECKSUMS_AT: usize = 0x08;
/// The first of the single numbers, the completion percentage.
pub(super) const NUMBERS_AT: usize = 0x10;
pub(super) const ENCRYPTED_AT: usize = 0x2c;
const COUNTERS_AT: usize = 0x30;
/// Where the game's own counters end.
pub(super) const COUNTERS_END: usize = 0x7c;
/// Where the uncovered squares of the map begin, how many there are, and how many whole
/// ones the uncovered parts make up.
#[cfg(test)]
pub(super) const UNCOVERED_AT: usize = 0x80;
const SECTION_COUNTS_AT: usize = 0x90;
/// Where the section contents begin, after the numbers and the section counts.
const SECTIONS_AT: usize = 0x100;
/// Where the values of the three characters begin.
pub(super) const CHARACTERS_AT: usize = 0x2c80;
/// The hour and the minute of the game's clock.
pub(super) const CLOCK_AT: usize = 0x2d04;
/// The last list section; its count is not with the others, whose room is full.
pub(super) const OTHER_ACTIVITIES_AT: usize = 0x2d0c;
/// How much ammunition of each kind each character has, after one word that says
/// for how many characters it is known.
pub(super) const AMMUNITION_AT: usize = 0x2d84;
/// Which weapons each character carries.
pub(super) const WEAPONS_AT: usize = 0x2e2c;
/// One byte a parachute jump, after the counts and the figures of the last part.
pub(super) const PARACHUTE_JUMPS_AT: usize = 0x2ff8;
pub(super) const WORD: usize = 4;

pub(super) const STUNT_JUMPS: u32 = 50;
pub(super) const MOSAICS: u32 = 50;
/// Rampages, flight school lessons and shooting range rounds.
pub(super) const MEDALS: usize = 39;
/// Triathlons and off-road races.
pub(super) const PLACES: usize = 9;
pub(super) const PEYOTE_PLANTS: u32 = 27;
/// The game shows the murder mystery as solved when these bits are all set.
pub(super) const MURDER_MYSTERY_STEPS: u32 = 7;
pub(super) const SALE_SIGNS: u32 = 15;
/// The game counts any used bridge bit up to this one.
pub(super) const BRIDGE_WORD_BITS: u32 = 96;

/// Append the progress table to a decrypted save. A body whose container
/// cannot be read gets a table that says so, and the save stays viewable.
/// `encrypted` says how the save's own file keeps the body.
#[must_use]
pub(crate) fn append_progress_table(mut decrypted: Vec<u8>, encrypted: bool) -> Vec<u8>
{
    let table = {
        let body = decrypted.get(HEADER_SIZE..).unwrap_or(&[]);
        // The table follows the save, so it starts where the save ends.
        let origin = body.len().saturating_add(TABLE_MARKER.len());
        build_table(body, origin, encrypted)
    };
    decrypted.extend_from_slice(&table);
    return decrypted;
}

/// Build the table for `body`; `origin` is the body offset of the byte after
/// the marker, which the table's own locations are relative to.
fn build_table(body: &[u8], origin: usize, encrypted: bool) -> Vec<u8>
{
    let mut numbers = Vec::new();
    let mut sections = Sections::default();
    let mut characters = Vec::new();
    if let Some(container) = Container::parse(body)
    {
        let progress = Progress::read(&container);
        write_sections(&mut sections, &progress);
        write_whereabouts(&mut characters, &progress);
        write_carried(&mut characters, progress.carried.as_ref());
        write_homes(&mut characters, &progress.homes);
        write_feats(&mut characters, &progress.feats);
        write_director(&mut characters, &progress);
        write_pastimes(&mut characters, &progress);
        put_u32(&mut numbers, STATUS_READ);
        put_u32(&mut numbers, 0);
        put_u32(&mut numbers, container.checksum.stored);
        put_u32(&mut numbers, container.checksum.computed);
        write_numbers(&mut numbers, &progress, origin);
    }
    else
    {
        write_sections(&mut sections, &Progress::unrecorded());
        write_whereabouts(&mut characters, &Progress::unrecorded());
        write_carried(&mut characters, None);
        write_homes(&mut characters, &Homes::default());
        write_feats(&mut characters, &Feats::default());
        write_director(&mut characters, &Progress::unrecorded());
        write_pastimes(&mut characters, &Progress::unrecorded());
        put_u32(&mut numbers, STATUS_UNREADABLE);
        put_u32(&mut numbers, 0);
        put_u32(&mut numbers, 0);
        put_u32(&mut numbers, 0);
        write_numbers(&mut numbers, &Progress::unrecorded(), origin);
    }
    numbers.resize(SECTION_COUNTS_AT, 0);
    overwrite(&mut numbers, ENCRYPTED_AT, u32::from(encrypted));
    for count in &sections.counts
    {
        put_u32(&mut numbers, *count);
    }
    numbers.resize(SECTIONS_AT, 0);
    let mut table = TABLE_MARKER.to_vec();
    table.extend_from_slice(&numbers);
    table.extend_from_slice(&sections.bytes);
    table.extend_from_slice(&characters);
    let size = u32::try_from(table.len()).unwrap_or(u32::MAX);
    overwrite(&mut table, TABLE_MARKER.len().saturating_add(SIZE_AT), size);
    return table;
}

fn overwrite(bytes: &mut [u8], at: usize, word: u32)
{
    if let Some(slot) = bytes.get_mut(at..at.saturating_add(WORD))
    {
        slot.copy_from_slice(&word.to_be_bytes());
    }
}

/// The single numbers from 0x10 up to the section counts.
fn write_numbers(numbers: &mut Vec<u8>, progress: &Progress, origin: usize)
{
    put_u32(numbers, progress.percentage.unwrap_or(f32::NAN).to_bits());
    put_i32(numbers, progress.full_completion.unwrap_or(NOT_RECORDED));
    let list = progress.completion.as_ref().and_then(|list| {
        let at = relative_offset(list.regular_at?, origin)?;
        return Some((at, count_u32(list.entries.len())));
    });
    let (list_at, list_count) = list.unwrap_or((0, 0));
    put_i32(numbers, list_at);
    put_u32(numbers, list_count);
    put_i32(numbers, progress.random_events_done().unwrap_or(NOT_RECORDED));
    put_i32(numbers, progress.bridges_done().unwrap_or(NOT_RECORDED));
    put_i32(numbers, progress.results.mission_golds.unwrap_or(NOT_RECORDED));
    numbers.resize(COUNTERS_AT, 0);
    for counter in &progress.counters
    {
        put_i32(numbers, counter.unwrap_or(NOT_RECORDED));
    }
    put_i32(numbers, progress.played.unwrap_or(NOT_RECORDED));
    let squares = progress.uncovered.and_then(|squares| return Some((relative_offset(squares.at, origin)?, count_u32(squares.count), squares.whole)));
    let (squares_at, square_count, whole_squares) = squares.unwrap_or((0, 0, 0));
    put_i32(numbers, squares_at);
    put_u32(numbers, square_count);
    put_u32(numbers, whole_squares);
}

fn write_sections(sections: &mut Sections, progress: &Progress)
{
    let list = progress.completion.as_ref();
    sections.completions(list, &items::MISSIONS);
    sections.completions(list, &items::HOBBIES);
    sections.completions(list, &items::STRANGERS);
    sections.completions(list, &items::RANDOM_EVENTS);
    sections.completions(list, &items::MISCELLANEOUS);
    sections.completions(list, &items::FRIENDS);
    sections.completions(list, &items::OPTIONAL_STRANGERS);
    sections.completions(list, &items::OPTIONAL_ACTIVITIES);
    for range in [
        items::LETTER_SCRAPS,
        items::SPACESHIP_PARTS,
        items::EPSILON_TRACTS,
        items::NUCLEAR_WASTE,
        items::SUBMARINE_PIECES,
    ]
    {
        sections.flags(range.count, |index| {
            return progress.packed_flag(range.first.checked_add(index)?);
        });
    }
    for mask in [progress.stunt_jumps_found, progress.stunt_jumps_completed]
    {
        sections.flags(STUNT_JUMPS, |index| return wide_bit(mask?, index));
    }
    sections.listed_flags(&items::BRIDGE_BITS, |bit| return progress.bridge_flag(bit));
    sections.listed_flags(&items::KNIFE_FLIGHT_BITS, |bit| return progress.bridge_flag(bit));
    sections.listed_flags(&items::WILDLIFE_BITS, |bit| {
        return wide_bit(u64::from(progress.wildlife?), bit);
    });
    sections.flags(MOSAICS, |index| return progress.mosaic_flag(index));
    write_results(sections, &progress.results);
    sections.bytes.resize(CHARACTERS_AT.saturating_sub(SECTIONS_AT), 0);
    sections.numbers(&progress.characters);
}

/// What follows the characters: two counts, who is played, the clock, the
/// activities nothing else is kept about, and where each character was last.
fn write_whereabouts(table: &mut Vec<u8>, progress: &Progress)
{
    let mut activities = Sections::default();
    activities.completions(progress.completion.as_ref(), &items::OTHER_ACTIVITIES);
    let Whereabouts { places, character, clock } = &progress.whereabouts;
    put_u32(table, activities.counts.first().copied().unwrap_or(0));
    put_u32(table, places.as_ref().map_or(0, |places| return count_u32(places.len())));
    put_i32(table, character.unwrap_or(NOT_RECORDED));
    for number in clock
    {
        put_i32(table, number.unwrap_or(NOT_RECORDED));
    }
    table.extend_from_slice(&activities.bytes);
    for place in places.unwrap_or_default()
    {
        for coordinate in place.unwrap_or([f32::NAN; 3])
        {
            put_u32(table, coordinate.to_bits());
        }
    }
    for flag in progress.results.killed
    {
        put_i32(table, flag.unwrap_or(NOT_RECORDED));
    }
}

/// After that: for how many characters it is known what they carry, the
/// ammunition of each, and his weapons, 1 for one he has. Ammunition that none of
/// his weapons takes is -1, as a number is that the save does not record.
fn write_carried(table: &mut Vec<u8>, carried: Option<&Carried>)
{
    put_u32(table, carried.map_or(0, |_| return count_u32(CHARACTERS)));
    for item in 0..AMMUNITION_ITEMS
    {
        let count = carried.and_then(|carried| return *carried.ammunition.get(item)?);
        put_i32(table, count.unwrap_or(NOT_RECORDED));
    }
    for item in 0..WEAPON_ITEMS
    {
        let is_carried = carried.and_then(|carried| return *carried.weapons.get(item)?);
        put_i32(table, is_carried.map_or(NOT_RECORDED, i32::from));
    }
}

/// How far east and north each character's home is, not a number
/// when it is not known.
fn write_homes(table: &mut Vec<u8>, homes: &Homes)
{
    for coordinate in homes.iter().flat_map(|home| return home.unwrap_or([f32::NAN; 2]))
    {
        put_u32(table, coordinate.to_bits());
    }
}

/// The part before the last, what the game's own list has no entry for: how many figures,
/// parachute jumps, stock car races and stunt plane trials follow, then these.
fn write_feats(table: &mut Vec<u8>, feats: &Feats)
{
    let mut parts = Sections::default();
    parts.numbers(&feats.figures);
    parts.flags(PARACHUTE_JUMPS, |jump| return word_bit(&[feats.jumps?], jump));
    parts.values(feats.stock_cars.as_deref(), STOCK_CAR_RACES);
    parts.values(feats.plane_trials.as_deref(), PLANE_TRIALS);
    for count in &parts.counts
    {
        put_u32(table, *count);
    }
    parts.bytes.resize(parts.bytes.len().next_multiple_of(WORD), 0);
    table.extend_from_slice(&parts.bytes);
}

/// Then what achievements ask for beside the story: the counts of the
/// nine lists after them, then how often a scene of the Director Mode was started,
/// the seconds in first person and how many weapons have every part, then a byte
/// for each actor of the story, of the crews and of the special ones, for each
/// animal and place, and for the Online character.
fn write_director(table: &mut Vec<u8>, progress: &Progress)
{
    let director = &progress.director;
    let mut parts = Sections::default();
    parts.numbers(&[director.scenes]);
    parts.numbers(&[progress.first_person]);
    parts.numbers(&[progress.carried.as_ref().map(|carried| return carried.complete)]);
    parts.listed_flags(&STORY_ACTORS, |bit| return word_bit(&[director.story_actors?], bit));
    parts.listed_flags(&CREW, |bit| return word_bit(&[director.crew?], bit));
    parts.listed_flags(&SPECIAL_ACTORS, |bit| return word_bit(&[director.special_actors?], bit));
    parts.listed_flags(&ANIMALS, |bit| return word_bit(&[director.animals?], bit));
    parts.listed_flags(&DIRECTOR_PLACES, |bit| return word_bit(&[director.places?], bit));
    parts.values(director.online_actor.map(|played| return [u8::from(played)]).as_ref().map(<[u8; 1]>::as_slice), 1);
    for count in &parts.counts
    {
        put_u32(table, *count);
    }
    parts.bytes.resize(parts.bytes.len().next_multiple_of(WORD), 0);
    table.extend_from_slice(&parts.bytes);
}

/// The last part: the counts of the five lists after them, then the six numbers of the
/// golden peyote plants, the Beast and the hunt, a byte for each target of a bail job,
/// for each hangar, slip, helipad and garage and for each shop, and for each objective of
/// a mission the hash of its statistic and what stands in it.
fn write_pastimes(table: &mut Vec<u8>, progress: &Progress)
{
    let Pastimes { golden_plants, beast, hunting, bail_alive, vehicle_homes, shops } = &progress.pastimes;
    let [score, hunter, photographer, weapons] = *hunting;
    let mut parts = Sections::default();
    parts.numbers(&[*golden_plants, *beast, score, hunter, photographer, weapons]);
    parts.values(bail_alive.as_deref(), BAIL_JOBS);
    parts.values(vehicle_homes.as_deref(), VEHICLE_HOME_COUNT);
    parts.values(shops.as_deref(), SHOPS);
    parts.bytes.resize(parts.bytes.len().next_multiple_of(WORD), 0);
    parts.counts.push(count_u32(progress.objectives.len()));
    for place in 0..OBJECTIVES
    {
        let objective = progress.objectives.get(place).copied().unwrap_or_default();
        put_u32(&mut parts.bytes, objective.stat);
        put_i32(&mut parts.bytes, objective.best.unwrap_or(NOT_RECORDED));
    }
    for count in &parts.counts
    {
        put_u32(table, *count);
    }
    table.extend_from_slice(&parts.bytes);
}

fn write_results(sections: &mut Sections, results: &Results)
{
    sections.records(results.missions.as_deref(), items::MISSION_RESULTS.len());
    sections.records(results.strangers.as_deref(), items::STRANGER_RESULTS.len());
    sections.records(results.medals.as_deref(), MEDALS);
    sections.records(results.places.as_deref(), PLACES);
    sections.values(results.property_owners.as_deref(), items::PROPERTIES.len());
    sections.flags(PEYOTE_PLANTS, |plant| return results.peyote_flag(plant));
    sections.flags(MURDER_MYSTERY_STEPS, |step| return results.murder_mystery_flag(step));
    sections.flags(SALE_SIGNS, |sign| return results.sale_sign_flag(sign));
}

/// The sections in table order. Each keeps its place whether or not the save
/// records it, so every section starts at a fixed offset.
#[derive(Default)]
struct Sections
{
    counts: Vec<u32>,
    bytes: Vec<u8>,
}

impl Sections
{
    /// A section of 24-byte records: the entry's label, its done flag and the
    /// offset of that flag in the decrypted save. The section is unrecorded
    /// unless the save's list holds every label.
    fn completions(&mut self, list: Option<&CompletionList>, labels: &[&str])
    {
        let found: Option<Vec<&Completion>> = list.and_then(|list| {
            return labels
                .iter()
                .map(|label| return list.entries.iter().find(|entry| return entry.label == *label))
                .collect();
        });
        self.counts.push(found.as_ref().map_or(0, |found| return count_u32(found.len())));
        for (index, label) in labels.iter().enumerate()
        {
            let mut name = label.as_bytes().to_vec();
            name.resize(LABEL_SIZE, 0);
            self.bytes.extend_from_slice(&name);
            let entry = found.as_ref().and_then(|found| return found.get(index).copied());
            put_u32(&mut self.bytes, u32::from(entry.is_some_and(|entry| return entry.done)));
            let done_at = entry.map_or(0, |entry| return entry.done_at.saturating_add(HEADER_SIZE));
            put_u32(&mut self.bytes, count_u32(done_at));
        }
    }

    /// A section of one byte per item, 1 when done. The section is unrecorded
    /// unless every flag can be read.
    fn flags(&mut self, count: u32, flag: impl Fn(u32) -> Option<bool>)
    {
        let indices: Vec<u32> = (0..count).collect();
        self.listed_flags(&indices, flag);
    }

    fn listed_flags(&mut self, bits: &[u32], flag: impl Fn(u32) -> Option<bool>)
    {
        let states: Option<Vec<u8>> = bits
            .iter()
            .map(|bit| return flag(*bit).map(u8::from))
            .collect();
        self.values(states.as_deref(), bits.len());
    }

    /// A section of one byte per item.
    fn values(&mut self, values: Option<&[u8]>, items: usize)
    {
        let values = values.filter(|values| return values.len() == items);
        self.counts.push(values.map_or(0, |values| return count_u32(values.len())));
        let filler = vec![0u8; items];
        self.bytes.extend_from_slice(values.unwrap_or(&filler));
    }

    /// A section of numbers, where one the save does not record is -1. It has
    /// no items when none of them is recorded.
    fn numbers(&mut self, numbers: &[Option<i32>])
    {
        let recorded = numbers.iter().any(Option::is_some);
        self.counts.push(if recorded { count_u32(numbers.len()) } else { 0 });
        for number in numbers
        {
            put_i32(&mut self.bytes, number.unwrap_or(NOT_RECORDED));
        }
    }

    /// A section of 24-byte records: the label, a done flag and the best
    /// result. An empty label marks a record this save cannot reach.
    fn records(&mut self, records: Option<&[ResultRecord]>, items: usize)
    {
        let records = records.filter(|records| return records.len() == items);
        self.counts.push(records.map_or(0, |records| return count_u32(records.len())));
        let Some(records) = records else
        {
            let size = items.saturating_mul(RECORD_SIZE);
            self.bytes.resize(self.bytes.len().saturating_add(size), 0);
            return;
        };
        for record in records
        {
            let mut label = record.label.as_bytes().to_vec();
            label.resize(LABEL_SIZE, 0);
            self.bytes.extend_from_slice(&label);
            put_u32(&mut self.bytes, u32::from(record.done));
            put_i32(&mut self.bytes, record.result);
        }
    }
}

impl Progress
{
    /// The progress of a save whose container cannot be read.
    fn unrecorded() -> Self
    {
        return Self {
            percentage: None,
            full_completion: None,
            completion: None,
            bridges: None,
            wildlife: None,
            mosaics: None,
            stunt_jumps_found: None,
            stunt_jumps_completed: None,
            packed: [None; 3],
            counters: vec![None; items::COUNTERS.len()],
            played: None,
            results: Results::default(),
            characters: vec![None; VALUE_COUNT],
            whereabouts: Whereabouts::default(),
            carried: None,
            homes: Homes::default(),
            uncovered: None,
            feats: Feats::default(),
            director: Director::default(),
            first_person: None,
            pastimes: Pastimes::default(),
            objectives: Vec::new(),
        };
    }

    /// How many random events are done. The game asks for any 14 of them.
    fn random_events_done(&self) -> Option<i32>
    {
        let list = self.completion.as_ref()?;
        let done = list
            .entries
            .iter()
            .filter(|entry| return entry.done && items::RANDOM_EVENTS.contains(&entry.label.as_str()))
            .count();
        return i32::try_from(done).ok();
    }

    /// How many flights under a bridge are done, counted as the game's own
    /// scripts count them: every set bit that is not a knife flight.
    fn bridges_done(&self) -> Option<i32>
    {
        let mut done = 0i32;
        for bit in 0..BRIDGE_WORD_BITS
        {
            let counted = self.bridge_flag(bit)? && !items::KNIFE_FLIGHT_BITS.contains(&bit);
            done = done.checked_add(i32::from(counted))?;
        }
        return Some(done);
    }
}

fn relative_offset(offset: usize, origin: usize) -> Option<i32>
{
    let offset = i64::try_from(offset).ok()?;
    let origin = i64::try_from(origin).ok()?;
    return i32::try_from(offset.checked_sub(origin)?).ok();
}

fn count_u32(count: usize) -> u32
{
    return u32::try_from(count).unwrap_or(u32::MAX);
}

fn put_u32(bytes: &mut Vec<u8>, value: u32)
{
    bytes.extend_from_slice(&value.to_be_bytes());
}

fn put_i32(bytes: &mut Vec<u8>, value: i32)
{
    bytes.extend_from_slice(&value.to_be_bytes());
}
