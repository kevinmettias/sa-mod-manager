//! What one instruction works on. The code that takes health away takes it from everybody, so its places are the
//! healths of all of them, and where each begins tells whose it is.

use super::RunningProgram;
use super::watch::{Use, WatchOptions, each_stop};
use crate::space::Space;
use crate::structure::likely_text;
use sa_mod_manager_byte_editing::values::{Endian, NumberKind, ValueKind};
use sa_mod_manager_machine_code::reading::{LONGEST, Touched, instructions, touched};
use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

/// An instruction that goes through a large part of the memory would never end.
const MOST_PLACES: usize = 5_000;

/// A place that the instruction worked on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsedPlace
{
    pub at: u64,
    pub count: u64,
    /// What stood there at the end, when that can be read.
    pub value: String,
    /// Where the thing begins that the value is most likely a part of.
    pub begins: Option<u64>,
    /// What the registers had in them the last time.
    pub registers: Vec<(String, u64)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsedPlaces
{
    pub instruction: String,
    /// How far from the beginning of its thing the value is.
    pub offset: Option<u64>,
    /// The most used first.
    pub places: Vec<UsedPlace>,
}

struct Seen
{
    touched: Touched,
    count: u64,
    registers: Vec<(&'static str, u64)>,
}

/// Watch the instruction at `at`, and give the places that it works on. `is_enough` is asked with their number
/// each time it is run, and `is_stopped` may be set from outside.
///
/// # Errors
/// When no instruction stands there that uses memory, or the program cannot be debugged.
pub fn used_places(program: &RunningProgram, at: u64, most_time: Duration, is_stopped: &AtomicBool, is_enough: &dyn Fn(usize) -> bool) -> Result<UsedPlaces, String>
{
    let bytes = (1..=LONGEST).rev().find_map(|length| return program.bytes(at, length)).unwrap_or_default();
    let instruction = instructions(&bytes, at, program.width(), 1).pop().map(|one| return one.text);
    let instruction = instruction.ok_or_else(|| return format!("nothing can be read at {}", program.name_of(at)))?;
    // Any number does for the registers here: it is only asked whether there is a place at all.
    if touched(&bytes, at, program.width(), &|_| return Some(0)).is_none()
    {
        return Err(format!("`{instruction}` at {} works on no place in memory", program.name_of(at)));
    }
    let mut seen: BTreeMap<u64, Seen> = BTreeMap::new();
    let options = WatchOptions { place: at, length: 1, purpose: Use::Run, most_time };
    each_stop(program, &options, is_stopped, &mut |state| {
        let register = |name: &str| return state.registers.iter().find(|(own, _)| return *own == name).map(|(_, value)| return *value);
        if let Some(touched) = touched(&bytes, at, program.width(), &register)
        {
            let one = seen.entry(touched.at).or_insert_with(|| return Seen { touched, count: 0, registers: Vec::new() });
            *one = Seen { touched, count: one.count.saturating_add(1), registers: state.registers.clone() };
        }
        return seen.len() < MOST_PLACES && !is_enough(seen.len());
    })?;
    let regions = program.regions();
    let offset = seen.values().find_map(|one| return one.touched.part_of).map(|(offset, _)| return offset);
    let mut places: Vec<UsedPlace> = seen.into_values().map(|Seen { touched, count, registers }| {
        let kind = match (touched.length, touched.is_real)
        {
            (4, true) => Some(NumberKind::F32),
            (8, true) => Some(NumberKind::F64),
            (1, _) => Some(NumberKind::U8),
            (2, _) => Some(NumberKind::U16),
            _ => None,
        };
        let value = match kind
        {
            Some(kind) => program.bytes(touched.at, touched.length).and_then(|bytes| return ValueKind::Number(kind, Endian::Little).show(&bytes)),
            // It is only moved from here to there, so what it is has to be guessed.
            None => likely_text(program, &regions, touched.at, touched.length.max(4)),
        };
        return UsedPlace {
            at: touched.at,
            count,
            value: value.unwrap_or_default(),
            begins: touched.part_of.map(|(_, begins)| return begins),
            registers: registers.into_iter().map(|(name, value)| return (name.to_string(), value)).collect(),
        };
    }).collect();
    places.sort_by_key(|place| return std::cmp::Reverse(place.count));
    return Ok(UsedPlaces { instruction, offset, places });
}
