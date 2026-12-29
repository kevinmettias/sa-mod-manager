//! What was changed in a program since it was loaded, and which file did it. A mod that comes as a
//! library puts jumps into the code of the game that lead to its own. So the code in memory is compared
//! with the file of the program, and every jump that is new is followed to where it ends.

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

use crate::space::{Module, Region, Space};
use sa_mod_manager_machine_code::Width;
use sa_mod_manager_machine_code::image::Image;
use sa_mod_manager_machine_code::reading::{Flow, Instruction, LONGEST, instructions, leaps};

/// Changed bytes with no more than so many between them are one change: some bytes of an address may
/// be the same before and after.
const APART: usize = 3;
/// So much is read at a time.
const STRIDE: usize = 0x1_0000;
/// A part of a program of which more is different than one byte in this many was packed in the file.
const PACKED_SHARE: usize = 5;
/// So many instructions of a stopover are read to see where it leads.
const STOPOVER: usize = 48;
/// Jumps lead from one to the next, but not without end.
const MOST_STOPOVERS: usize = 4;

/// Bytes of a program that are not what its file says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change
{
    pub at: u64,
    /// What the file has there. Nothing where the file is packed and does not tell.
    pub before: Option<Vec<u8>>,
    pub now: Vec<u8>,
    /// It is code, and not a number or an address that the code uses.
    pub is_code: bool,
    /// Where it leads to, outside of the program.
    pub leads_to: Option<u64>,
    /// The file that is reached there in the end, by its place in the list of modules.
    pub module: Option<usize>,
}

impl Change
{
    #[must_use]
    pub fn end(&self) -> u64
    {
        return self.at.saturating_add(u64::try_from(self.now.len()).unwrap_or(u64::MAX));
    }
}

/// What was found out about one program.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found
{
    pub changes: Vec<Change>,
    /// The parts whose code is packed in the file. There only the jumps that lead out are found.
    pub packed: Vec<String>,
}

/// What stands outside of the program that is looked at.
struct Surroundings<'space>
{
    space: &'space dyn Space,
    module: &'space Module,
    /// Where code can run, in ascending order.
    runs: Vec<Region>,
}

/// A stretch of changed bytes that one change made.
struct Part
{
    from: usize,
    to: usize,
    leads_to: Option<u64>,
}

/// Compare `module` with `file`, which it was loaded from.
///
/// # Errors
/// When the file is no program, or one of another kind than the one that runs.
pub fn changes(space: &dyn Space, module: &Module, file: &[u8]) -> Result<Found, String>
{
    let image = Image::of(file).ok_or_else(|| return format!("{} is no program of Windows", module.path))?;
    if image.width != space.width()
    {
        return Err(format!("{} is not the file that {} was loaded from", module.path, module.name));
    }
    let mut runs = space.regions();
    runs.retain(|region| return region.is_executable);
    let around = Surroundings { space, module, runs };
    let moved = image.moved(file);
    let filled = filled_in(&image, file);
    let mut found = Found::default();
    for section in image.sections.iter().filter(|section| return !section.is_writable && section.held > 0)
    {
        let before = image.loaded(file, section, &moved, module.base);
        let at = module.base.saturating_add(section.address.saturating_sub(image.base));
        let now = around.memory(at, before.len());
        let differing = before.iter().zip(&now).filter(|(before, now)| return now.is_some_and(|now| return now != **before)).count();
        if section.is_code && differing > before.len().checked_div(PACKED_SHARE).unwrap_or(0)
        {
            found.packed.push(section.name.clone());
            found.changes.extend(around.leaps_out(at, &now));
            continue;
        }
        for (from, to) in stretches(&before, &now)
        {
            let start = at.saturating_add(u64::try_from(from).unwrap_or(0));
            let place = start.saturating_sub(module.base).saturating_add(image.base);
            if filled.iter().any(|(from, to)| return (*from..*to).contains(&place))
            {
                continue;
            }
            for Part { from, to, leads_to } in around.parts(at, &now, from, to, section.is_code)
            {
                found.changes.push(Change {
                    at: at.saturating_add(u64::try_from(from).unwrap_or(0)),
                    before: before.get(from..to).map(<[u8]>::to_vec),
                    now: now.get(from..to).unwrap_or_default().iter().map(|byte| return byte.unwrap_or(0)).collect(),
                    is_code: section.is_code,
                    leads_to,
                    module: leads_to.and_then(|leads_to| return around.reached(leads_to)),
                });
            }
        }
    }
    // The system itself writes the address of its own functions into parts that nobody else may write to.
    found.changes.retain(|change| return change.is_code || !is_own_address(space, change));
    return Ok(found);
}

/// Where the functions of other files stand in a program, as the addresses it was built for.
fn filled_in(image: &Image, file: &[u8]) -> Vec<(u64, u64)>
{
    let step = u64::try_from(image.width.pointer_bytes()).unwrap_or(8);
    let mut filled: Vec<(u64, u64)> = image.import_slots(file).iter().map(|slot| return (slot.address, slot.address.saturating_add(step))).collect();
    filled.sort_unstable();
    // Slots stand side by side, and one stretch is found faster than a thousand slots.
    let mut joined: Vec<(u64, u64)> = Vec::new();
    for (from, to) in filled.into_iter().chain(image.import_addresses().map(|(at, size)| return (at, at.saturating_add(size))))
    {
        match joined.last_mut()
        {
            Some(last) if last.1 == from => last.1 = to,
            _ => joined.push((from, to)),
        }
    }
    return joined;
}

/// An address that leads into the program itself or into the parts of the system beside it was put there
/// when the program was loaded.
fn is_own_address(space: &dyn Space, change: &Change) -> bool
{
    let Some(module) = change.module.and_then(|index| return space.modules().get(index)) else
    {
        return false;
    };
    return ["ntdll.dll", "ntdll32.dll", "wow64.dll"].iter().any(|own| return module.name.eq_ignore_ascii_case(own));
}

/// From where to where the bytes are not the same.
fn stretches(before: &[u8], now: &[Option<u8>]) -> Vec<(usize, usize)>
{
    let mut found: Vec<(usize, usize)> = Vec::new();
    for (index, (before, now)) in before.iter().zip(now).enumerate()
    {
        if now.is_none_or(|now| return now == *before)
        {
            continue;
        }
        let end = index.saturating_add(1);
        match found.last_mut()
        {
            Some(last) if index.saturating_sub(last.1) <= APART => last.1 = end,
            _ => found.push((index, end)),
        }
    }
    return found;
}

impl Surroundings<'_>
{
    /// What stands in memory, with nothing where it cannot be read.
    fn memory(&self, at: u64, length: usize) -> Vec<Option<u8>>
    {
        let mut found = Vec::with_capacity(length);
        while found.len() < length
        {
            let from = at.saturating_add(u64::try_from(found.len()).unwrap_or(0));
            let count = length.saturating_sub(found.len()).min(STRIDE);
            match self.space.bytes(from, count)
            {
                Some(bytes) => found.extend(bytes.into_iter().map(Some)),
                // One page of the stretch may be shut, and the others are read all the same.
                None if count > PAGE => self.pages(from, count, &mut found),
                None => found.resize(found.len().saturating_add(count), None),
            }
        }
        return found;
    }

    fn pages(&self, at: u64, length: usize, found: &mut Vec<Option<u8>>)
    {
        for into in (0..length).step_by(PAGE)
        {
            let count = length.saturating_sub(into).min(PAGE);
            let bytes = self.space.bytes(at.saturating_add(u64::try_from(into).unwrap_or(0)), count);
            match bytes
            {
                Some(bytes) => found.extend(bytes.into_iter().map(Some)),
                None => found.resize(found.len().saturating_add(count), None),
            }
        }
    }

    /// Whether code can run there that is not the program's own.
    fn is_foreign_code(&self, at: u64) -> bool
    {
        if self.module.holds(at)
        {
            return false;
        }
        let after = self.runs.partition_point(|region| return region.at <= at);
        return after.checked_sub(1).and_then(|index| return self.runs.get(index)).is_some_and(|region| return at < region.end());
    }

    /// The bytes `from..to` of `now`, which begins at `at`, by where they lead to outside of the program.
    /// Two calls that stand side by side may have been turned to two mods.
    fn parts(&self, at: u64, now: &[Option<u8>], from: usize, to: usize, is_code: bool) -> Vec<Part>
    {
        let step = self.space.width().pointer_bytes();
        // When a call is turned elsewhere, only its address changes, and it begins a few bytes before.
        for back in 0..=if is_code { step.min(from) } else { 0 }
        {
            let start = from.saturating_sub(back);
            let row = if is_code { self.row(at, now, start, to) } else { Vec::new() };
            if row.first().is_none_or(|first| return start.saturating_add(first.bytes.len()) <= from)
            {
                continue;
            }
            let into = |one: &Instruction| return usize::try_from(one.at.saturating_sub(at)).unwrap_or(to);
            let leaps: Vec<(usize, u64)> = row.iter().filter_map(|one| return Some((into(one), self.leap(one)?))).collect();
            let ends = leaps.iter().skip(1).map(|(begin, _)| return *begin).chain([to]);
            let begins = [start].into_iter().chain(leaps.iter().skip(1).map(|(begin, _)| return *begin));
            let parts = begins.zip(ends).zip(&leaps);
            let parts: Vec<Part> = parts.map(|((from, to), (_, leads_to))| return Part { from, to, leads_to: Some(*leads_to) }).collect();
            if !parts.is_empty()
            {
                return parts;
            }
        }
        let first = from.saturating_sub(step.saturating_sub(1));
        let leads_to = (first..to).find_map(|start| {
            let bytes: Option<Vec<u8>> = now.get(start..start.checked_add(step)?)?.iter().copied().collect();
            return address(&bytes?).filter(|leads_to| return self.is_foreign_code(*leads_to));
        });
        return vec![Part { from, to, leads_to }];
    }

    /// The instructions from `start` on that begin before `to`.
    fn row(&self, at: u64, now: &[Option<u8>], start: usize, to: usize) -> Vec<Instruction>
    {
        let end = to.saturating_add(LONGEST).min(now.len());
        let bytes: Vec<u8> = now.get(start..end).unwrap_or_default().iter().map_while(|byte| return *byte).collect();
        let begin = at.saturating_add(u64::try_from(start).unwrap_or(0));
        let mut row = instructions(&bytes, begin, self.space.width(), to.saturating_sub(start).max(1));
        let stop = at.saturating_add(u64::try_from(to).unwrap_or(0));
        row.retain(|one| return one.at < stop);
        return row;
    }

    /// Where a jump or a call leads to, when it leaves the program.
    fn leap(&self, one: &Instruction) -> Option<u64>
    {
        if !matches!(one.flow, Flow::Jump | Flow::Call | Flow::Branch)
        {
            return None;
        }
        let through = || return self.space.pointer(one.memory?);
        return one.target.or_else(through).filter(|leads_to| return self.is_foreign_code(*leads_to));
    }

    /// The file that is reached from `at` in the end. Between the game and a mod there is often a little
    /// code in memory of its own, which saves what the game needs and goes on.
    fn reached(&self, at: u64) -> Option<usize>
    {
        let mut ahead = vec![at];
        let mut seen = Vec::new();
        while let Some(at) = ahead.pop()
        {
            if let Some(index) = self.space.modules().iter().position(|module| return module.holds(at))
            {
                return Some(index);
            }
            if seen.len() >= MOST_STOPOVERS || seen.contains(&at)
            {
                continue;
            }
            seen.push(at);
            let room = (1..=STOPOVER).rev().find_map(|count| return self.space.bytes(at, count.saturating_mul(4)));
            let code = instructions(&room.unwrap_or_default(), at, self.space.width(), STOPOVER);
            let mut next = Vec::new();
            for one in &code
            {
                next.extend(self.leap(one));
                next.extend(self.named_in(one));
                if one.flow == Flow::Jump || one.flow == Flow::Return
                {
                    break;
                }
            }
            // The first way out is the one to follow first.
            ahead.extend(next.into_iter().rev());
        }
        return None;
    }

    /// The address of foreign code that stands in an instruction, as in `push` or `mov`.
    fn named_in(&self, one: &Instruction) -> Option<u64>
    {
        let step = self.space.width().pointer_bytes();
        let last = one.bytes.len().checked_sub(step)?;
        return address(one.bytes.get(last..)?).filter(|leads_to| return self.is_foreign_code(*leads_to));
    }

    /// The jumps and calls in the code of the program that lead straight into other code. A program that
    /// nobody changed has none: it reaches others through its table of imports.
    fn leaps_out(&self, at: u64, now: &[Option<u8>]) -> Vec<Change>
    {
        let mut found = Vec::new();
        let mut from = 0_usize;
        for stretch in now.split_inclusive(Option::is_none)
        {
            let bytes: Vec<u8> = stretch.iter().map_while(|byte| return *byte).collect();
            let start = at.saturating_add(u64::try_from(from).unwrap_or(0));
            from = from.saturating_add(stretch.len());
            for leap in leaps(&bytes, start, self.space.width(), &|leads_to| return self.is_foreign_code(leads_to))
            {
                let own = usize::try_from(leap.at.saturating_sub(start)).unwrap_or(usize::MAX);
                let module = self.reached(leap.leads_to);
                // Bytes that are no code can look like a jump to anywhere, but seldom like one into a file.
                if module.is_some()
                {
                    found.push(Change {
                        at: leap.at,
                        before: None,
                        now: bytes.get(own..own.saturating_add(leap.length)).unwrap_or_default().to_vec(),
                        is_code: true,
                        leads_to: Some(leap.leads_to),
                        module,
                    });
                }
            }
        }
        return found;
    }
}

const PAGE: usize = 0x1000;

fn address(bytes: &[u8]) -> Option<u64>
{
    return match Width::of_pointer(bytes.len())?
    {
        Width::Bits32 => bytes.first_chunk().map(|bytes| return u64::from(u32::from_le_bytes(*bytes))),
        Width::Bits64 => bytes.first_chunk().map(|bytes| return u64::from_le_bytes(*bytes)),
    };
}
