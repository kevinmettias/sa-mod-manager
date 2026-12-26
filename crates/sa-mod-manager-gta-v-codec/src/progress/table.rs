//! The progress table: a small fixed-layout block the codec appends after the
//! decrypted save, so package data can describe it with plain offsets.
//!
//! Every offset below is counted from the end of [`TABLE_MARKER`]. The full
//! table is documented in `docs/formats/gta-v-save.md` and described by
//! `packages/gta-v/save-layout.toml`; a change to the layout needs a new
//! marker. A section the save does not record has the count 0, and a number it
//! does not record is -1 (or NaN), so nothing unrecorded reads as "not done".
//!
//! The last section holds the values that can be changed. [`DecodedSave`] reads
//! them back when a changed save is encoded.

use super::characters::VALUE_COUNT;
use super::items;
use super::results::{ResultRecord, Results};
use super::{Completion, CompletionList, LABEL_SIZE, Progress, wide_bit};
use crate::pso::Container;
use crate::{HEADER_SIZE, read_u32_be};

/// Marks the start of the progress table; package data anchors on it.
pub const TABLE_MARKER: &[u8; 16] = b"GTA-V-PROGRESS-3";

/// The container could not be read; every count is 0.
const STATUS_UNREADABLE: u32 = 0;
/// The container was read.
const STATUS_READ: u32 = 1;
const NOT_RECORDED: i32 = -1;
/// A label and two words.
const RECORD_SIZE: usize = 24;

const SIZE_AT: usize = 0x04;
/// The stored and the recomputed container checksum, one word each.
const CHECKSUMS_AT: usize = 0x08;
const ENCRYPTED_AT: usize = 0x2c;
const COUNTERS_AT: usize = 0x30;
const SECTION_COUNTS_AT: usize = 0x90;
/// Where the section contents begin, after the numbers and the section counts.
const SECTIONS_AT: usize = 0x100;
/// Where the values of the three characters begin, the last section.
const CHARACTERS_AT: usize = 0x2c80;
const WORD: usize = 4;

const LETTER_SCRAPS: PackedRange = PackedRange { first: 705, count: 50 };
const SPACESHIP_PARTS: PackedRange = PackedRange { first: 755, count: 50 };
const EPSILON_TRACTS: PackedRange = PackedRange { first: 805, count: 10 };
const NUCLEAR_WASTE: PackedRange = PackedRange { first: 815, count: 30 };
const SUBMARINE_PIECES: PackedRange = PackedRange { first: 845, count: 30 };
const STUNT_JUMPS: u32 = 50;
const MOSAICS: u32 = 50;
/// Rampages, flight school lessons and shooting range rounds.
const MEDALS: usize = 39;
/// Triathlons and off-road races.
const PLACES: usize = 9;
const PEYOTE_PLANTS: u32 = 27;
/// The game shows the murder mystery as solved when these bits are all set.
const MURDER_MYSTERY_STEPS: u32 = 7;
const SALE_SIGNS: u32 = 15;
/// The game counts any used bridge bit up to this one.
const BRIDGE_WORD_BITS: u32 = 96;

/// A run of flags the game's scripts address by consecutive indices.
#[derive(Clone, Copy)]
struct PackedRange
{
    first: u32,
    count: u32,
}

/// A decrypted save with its table, as [`append_progress_table`] made it and a
/// caller may have changed it since.
pub(crate) struct DecodedSave<'a>
{
    /// The header and the body, without the table.
    pub(crate) save: &'a [u8],
    /// The table, from the end of its marker.
    table: &'a [u8],
}

impl<'a> DecodedSave<'a>
{
    /// Split the bytes at the table: the last marker whose table ends where
    /// the bytes end.
    pub(crate) fn split(decoded: &'a [u8]) -> Option<Self>
    {
        let marker_at = decoded
            .windows(TABLE_MARKER.len())
            .rposition(|window| return window == TABLE_MARKER.as_slice())?;
        let (save, marked) = decoded.split_at_checked(marker_at)?;
        let table = marked.get(TABLE_MARKER.len()..)?;
        let size = usize::try_from(read_u32_be(table, SIZE_AT)?).ok()?;
        return (size == marked.len()).then_some(Self { save, table });
    }

    pub(crate) fn is_readable(&self) -> bool
    {
        return read_u32_be(self.table, 0) == Some(STATUS_READ);
    }

    /// Whether the checksum was right when the save was decoded.
    pub(crate) fn was_undamaged(&self) -> bool
    {
        let computed_at = CHECKSUMS_AT.saturating_add(WORD);
        return read_u32_be(self.table, CHECKSUMS_AT) == read_u32_be(self.table, computed_at);
    }

    pub(crate) fn was_encrypted(&self) -> bool
    {
        return read_u32_be(self.table, ENCRYPTED_AT) == Some(1);
    }

    /// The values of the three characters, as the table holds them now.
    pub(crate) fn characters(&self) -> Vec<i32>
    {
        return self
            .table
            .get(CHARACTERS_AT..)
            .unwrap_or(&[])
            .chunks_exact(WORD)
            .filter_map(|word| return read_u32_be(word, 0).map(u32::cast_signed))
            .collect();
    }

    /// Whether a save decodes to the same table, apart from its checksums.
    pub(crate) fn has_table_of(&self, other: &Self) -> bool
    {
        let checksums_end = CHECKSUMS_AT.saturating_add(WORD).saturating_add(WORD);
        return self.table.get(..CHECKSUMS_AT) == other.table.get(..CHECKSUMS_AT)
            && self.table.get(checksums_end..) == other.table.get(checksums_end..);
    }
}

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
    if let Some(container) = Container::parse(body)
    {
        let progress = Progress::read(&container);
        write_sections(&mut sections, &progress);
        put_u32(&mut numbers, STATUS_READ);
        put_u32(&mut numbers, 0);
        put_u32(&mut numbers, container.checksum.stored);
        put_u32(&mut numbers, container.checksum.computed);
        write_numbers(&mut numbers, &progress, origin);
    }
    else
    {
        write_sections(&mut sections, &Progress::unrecorded());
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
        LETTER_SCRAPS,
        SPACESHIP_PARTS,
        EPSILON_TRACTS,
        NUCLEAR_WASTE,
        SUBMARINE_PIECES,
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
            results: Results::default(),
            characters: vec![None; VALUE_COUNT],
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
