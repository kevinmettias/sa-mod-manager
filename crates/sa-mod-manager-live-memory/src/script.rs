//! Changes to the code of a running program, written as text: where to put which
//! instructions, with names for places, memory of their own for new code, and a search
//! for the place, so that the script works with other versions of the program too. The
//! language is that of the common memory tool, so its scripts can be used here.
//!
//! A script is worked out as a whole before anything is written. When something in it is
//! wrong, the program is as it was.

mod layout;
mod reading;
pub mod starting;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

use self::layout::laid_out;
use self::reading::{Command, Line, lines_of};
use crate::place::{Names, Place};
use crate::scan::{Area, Condition, Progress, Scan, Sought};
use crate::space::Space;
use sa_mod_manager_byte_editing::search::BytePattern;
use serde::{Deserialize, Serialize};
use std::ops::Range;

/// Nobody needs more, and a slip of the pen must not take all the memory there is.
const MOST_RESERVED: usize = 1 << 28;

/// One stretch that was changed, and what was there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Changed
{
    pub at: u64,
    pub before: Vec<u8>,
    pub after: Vec<u8>,
}

/// What a script did, with all it takes to undo it, also from another run of the manager.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Applied
{
    pub changes: Vec<Changed>,
    /// Memory that was taken for it.
    pub reserved: Names,
    /// Names that it gave to everybody.
    pub shared: Names,
}

/// The two halves of a script. One without halves is only switched on.
struct Halves
{
    on: Vec<Line>,
    off: Vec<Line>,
}

fn halves_of(script: &str) -> Result<Halves, String>
{
    let mut halves = Halves { on: Vec::new(), off: Vec::new() };
    let mut is_off = false;
    for line in lines_of(script)?
    {
        match &line.command
        {
            Command::Half { is_on } => is_off = !is_on,
            _ if is_off => halves.off.push(line),
            _ => halves.on.push(line),
        }
    }
    return Ok(halves);
}

/// Whether the script can be read, without a program to use it on.
///
/// # Errors
/// What is wrong with it, and in which line.
pub fn check(script: &str) -> Result<(), String>
{
    let halves = halves_of(script)?;
    return if halves.on.is_empty() { Err("the script does nothing".to_string()) } else { Ok(()) };
}

/// Do what the script says for being switched on. `names` are those that other scripts and the person gave.
///
/// # Errors
/// What is wrong, and in which line. Nothing is changed then.
pub fn switch_on(space: &dyn Space, script: &str, names: &Names) -> Result<Applied, String>
{
    let halves = halves_of(script)?;
    return run(space, &halves.on, names, &Names::new());
}

/// Undo what was done, as the script says, or else by putting back what was there.
///
/// # Errors
/// What went wrong. The changes may then still be there.
pub fn switch_off(space: &dyn Space, script: &str, names: &Names, applied: &Applied) -> Result<(), String>
{
    let halves = halves_of(script)?;
    let has_own_way = halves.off.iter().any(|line| return matches!(line.command, Command::Place(_) | Command::Label(_)));
    if has_own_way
    {
        let mut known = names.clone();
        known.extend(applied.reserved.clone());
        known.extend(applied.shared.clone());
        run(space, &halves.off, &known, &applied.reserved)?;
    }
    else
    {
        put_back(space, &applied.changes)?;
    }
    for at in applied.reserved.values()
    {
        // What the script itself gave back is gone already.
        let _ = space.release(*at);
    }
    return Ok(());
}

fn put_back(space: &dyn Space, changes: &[Changed]) -> Result<(), String>
{
    for change in changes.iter().rev()
    {
        space.write(change.at, &change.before)?;
    }
    return Ok(());
}

fn run(space: &dyn Space, lines: &[Line], names: &Names, reserved_before: &Names) -> Result<Applied, String>
{
    let mut applied = Applied::default();
    let done = prepare(space, lines, names, reserved_before, &mut applied).and_then(|writes| return write_all(space, &writes, &mut applied));
    if let Err(why) = done
    {
        // As if nothing had been: the changes first, then the memory they may point into.
        let _ = put_back(space, &applied.changes);
        for at in applied.reserved.values()
        {
            let _ = space.release(*at);
        }
        return Err(why);
    }
    return Ok(applied);
}

/// Find and reserve what the script asks for, and work out every byte it writes.
fn prepare(space: &dyn Space, lines: &[Line], names: &Names, reserved_before: &Names, applied: &mut Applied) -> Result<Vec<(u64, Vec<u8>)>, String>
{
    let mut known = names.clone();
    let mut to_share = Vec::new();
    let mut code = Vec::new();
    for line in lines
    {
        let refused = |why: String| return format!("line {}: {why}", line.number);
        match &line.command
        {
            Command::Reserve { name, size, near } => {
                if *size == 0 || *size > MOST_RESERVED
                {
                    return Err(refused(format!("{size} bytes cannot be reserved")));
                }
                let near = near.as_ref().map(|near| return found(space, near, &known).map_err(refused)).transpose()?;
                let at = space.reserve(near.or_else(|| return space.modules().first().map(|main| return main.base)), *size).map_err(refused)?;
                known.insert(name.clone(), at);
                applied.reserved.insert(name.clone(), at);
            }
            Command::Release { name } => {
                // The memory is given back when the script is off, after the code that used it is gone.
                if !reserved_before.contains_key(name)
                {
                    return Err(refused(format!("`{name}` is no memory that this script reserved")));
                }
            }
            Command::Search { name, area, pattern } => {
                let at = search(space, area, pattern, &known).map_err(refused)?;
                known.insert(name.clone(), at);
            }
            Command::Expect { place, bytes } => {
                let at = found(space, place, &known).map_err(refused)?;
                let there = space.bytes(at, bytes.length()).ok_or_else(|| return refused(format!("nothing can be read at `{place}`")))?;
                if !bytes.matches(&there)
                {
                    let there: Vec<String> = there.iter().map(|byte| return format!("{byte:02X}")).collect();
                    return Err(refused(format!("`{place}` has {} and not {bytes}, so this is another version of the program", there.join(" "))));
                }
            }
            Command::Share { name } => to_share.push((line.number, name.clone())),
            Command::Unshare { .. } | Command::Announce { .. } | Command::Half { .. } => {}
            Command::Label(_) | Command::Place(_) | Command::Data(_) | Command::Copy { .. } | Command::Skip { .. } | Command::Instruction(_) => code.push(line),
        }
    }
    let laid = laid_out(space, &code, &known)?;
    for (number, name) in to_share
    {
        let at = laid.names.get(&name).ok_or_else(|| return format!("line {number}: `{name}` was never given a place"))?;
        applied.shared.insert(name, *at);
    }
    return Ok(laid.writes);
}

fn write_all(space: &dyn Space, writes: &[(u64, Vec<u8>)], applied: &mut Applied) -> Result<(), String>
{
    let is_own = |at: u64| return applied.reserved.values().any(|own| return at >= *own && at.saturating_sub(*own) < u64::try_from(MOST_RESERVED).unwrap_or(0));
    // New code first, and then the jump into it: the program goes on running meanwhile.
    let (own, theirs): (Vec<_>, Vec<_>) = writes.iter().partition(|(at, _)| return is_own(*at));
    let mut changes = Vec::new();
    let mut fault = None;
    for (at, bytes) in own.into_iter().chain(theirs)
    {
        let written = space.bytes(*at, bytes.len()).ok_or_else(|| return format!("nothing can be read at {}", space.name_of(*at)));
        match written.and_then(|before| return space.write(*at, bytes).map(|()| return before))
        {
            Ok(before) => changes.push(Changed { at: *at, before, after: bytes.clone() }),
            Err(why) => {
                fault = Some(why);
                break;
            }
        }
    }
    applied.changes = changes;
    return fault.map_or(Ok(()), Err);
}

fn found(space: &dyn Space, place: &str, names: &Names) -> Result<u64, String>
{
    return Place::parse(place)?.find(space, names).ok_or_else(|| return format!("`{place}` is nowhere in this program"));
}

/// Where a search in a script looks.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Searched
{
    Everywhere,
    Module(String),
    Between(String, String),
}

fn search(space: &dyn Space, searched: &Searched, pattern: &BytePattern, names: &Names) -> Result<u64, String>
{
    let range: Range<u64> = match searched
    {
        Searched::Everywhere => 0..space.end(),
        Searched::Module(name) => {
            let module = if name == crate::place::MAIN { space.modules().first() } else { space.module(name) };
            // A script for one program is often used with the same program under another name.
            let is_program = name.to_ascii_lowercase().ends_with(".exe");
            let module = module.or_else(|| return space.modules().first().filter(|_| return is_program));
            let module = module.ok_or_else(|| return format!("the program has not loaded `{name}`"))?;
            module.base..module.base.saturating_add(module.size)
        }
        Searched::Between(from, to) => found(space, from, names)?..found(space, to, names)?,
    };
    let area = Area { range, is_only_writable: false, has_mapped: true, alignment: None };
    let scan = Scan::first(space, Sought::Pattern(pattern.clone()), &Condition::Unknown, &area, &Progress::default())?;
    return scan.places(1).first().map(|place| return place.at).ok_or_else(|| return format!("{pattern} is not in the program, which is likely another version"));
}
