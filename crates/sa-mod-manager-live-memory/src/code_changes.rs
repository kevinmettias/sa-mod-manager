//! What was changed in a program since it was loaded, and which file did it. A mod that comes as a
//! library puts jumps into the code of the game that lead to its own. So the code in memory is compared
//! with the file of the program, and every jump that is new is followed to where it ends.

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;
mod whole;

pub use self::whole::Texts;
use self::whole::{text_around, whole_instructions};
use crate::space::{Module, Space};
use crate::ways::{Ways, is_of_system, is_size};
use sa_mod_manager_machine_code::Width;
use sa_mod_manager_machine_code::image::Image;
use sa_mod_manager_machine_code::reading::{Instruction, LONGEST, instructions, leaps, uses};

/// Changed bytes with no more than so many between them are one change: some bytes of an address may
/// be the same before and after.
const APART: usize = 3;
/// So much is read at a time.
const STRIDE: usize = 0x1_0000;
/// A part of a program of which more is different than one byte in this many was packed in the file.
const PACKED_SHARE: usize = 5;

/// Bytes of a program that are not what its file says: whole instructions, a whole address or a whole text
/// where it is known that they are one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change
{
    pub at: u64,
    /// What the file has there. Nothing where the file is packed and does not tell.
    pub before: Option<Vec<u8>>,
    pub now: Vec<u8>,
    /// It is code, and not a number or an address that the code uses.
    pub is_code: bool,
    /// Where it leads to outside of the program, or the place there that it uses.
    pub leads_to: Option<u64>,
    /// The file that is reached there in the end, by its place in the list of modules.
    pub module: Option<usize>,
    /// What it says, when it is a text.
    pub texts: Option<Texts>,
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

/// The program that is looked at, and what stands outside of it.
struct Surroundings<'space>
{
    space: &'space dyn Space,
    module: &'space Module,
    ways: Ways<'space>,
}

/// A stretch of changed bytes that one change made.
struct Part
{
    from: usize,
    to: usize,
    leads_to: Option<u64>,
    texts: Option<Texts>,
}

/// One part of a program, as its file has it and as it is now.
struct Compared<'bytes>
{
    /// Where it begins in memory.
    at: u64,
    before: &'bytes [u8],
    now: &'bytes [Option<u8>],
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
    let around = Surroundings { space, module, ways: Ways::out_of(space, Some(module)) };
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
        let mut changed = stretches(&before, &now);
        changed.retain(|(from, _)| {
            let start = at.saturating_add(u64::try_from(*from).unwrap_or(0));
            let place = start.saturating_sub(module.base).saturating_add(image.base);
            return !filled.iter().any(|(from, to)| return (*from..*to).contains(&place));
        });
        let compared = Compared { at, before: &before, now: &now };
        let parts: Vec<Part> = if section.is_code
        {
            let whole = whole_instructions(changed, &before, &now, image.width);
            whole.into_iter().flat_map(|(from, to)| return around.code_parts(&compared, from, to)).collect()
        }
        else
        {
            around.value_parts(&compared, &changed)
        };
        for Part { from, to, leads_to, texts } in parts
        {
            found.changes.push(Change {
                at: at.saturating_add(u64::try_from(from).unwrap_or(0)),
                before: before.get(from..to).map(<[u8]>::to_vec),
                now: now.get(from..to).unwrap_or_default().iter().map(|byte| return byte.unwrap_or(0)).collect(),
                is_code: section.is_code,
                leads_to,
                module: leads_to.and_then(|leads_to| return around.ways.reached(leads_to)),
                texts,
            });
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

    /// The bytes `from..to` of a part with code, by where they lead to outside of the program. Two calls that
    /// stand side by side may have been turned to two mods.
    fn code_parts(&self, compared: &Compared<'_>, from: usize, to: usize) -> Vec<Part>
    {
        let Compared { at, now, .. } = *compared;
        // Mostly `from` is where an instruction begins. Where that could not be told, a call that was turned
        // elsewhere begins a few bytes before the address that changed.
        for back in 0..=self.space.width().pointer_bytes().min(from)
        {
            let start = from.saturating_sub(back);
            let row = self.row(at, now, start, to);
            if row.first().is_none_or(|first| return start.saturating_add(first.bytes.len()) <= from)
            {
                continue;
            }
            let into = |one: &Instruction| return usize::try_from(one.at.saturating_sub(at)).unwrap_or(to);
            let leaps: Vec<(usize, u64)> = row.iter().filter_map(|one| return Some((into(one), self.ways.leap(one)?))).collect();
            let ends = leaps.iter().skip(1).map(|(begin, _)| return *begin).chain([to]);
            let begins = [start].into_iter().chain(leaps.iter().skip(1).map(|(begin, _)| return *begin));
            let parts = begins.zip(ends).zip(&leaps);
            let parts: Vec<Part> = parts.map(|((from, to), (_, leads_to))| return Part { from, to, leads_to: Some(*leads_to), texts: None }).collect();
            if !parts.is_empty()
            {
                return parts;
            }
        }
        // Instead of going to the code of a mod it can use a number or a list that the mod keeps, or hand on the
        // address of a function. An address can stand in a table between the code as well.
        let bytes: Vec<u8> = now.get(from..to).unwrap_or_default().iter().map_while(|byte| return *byte).collect();
        let begin = at.saturating_add(u64::try_from(from).unwrap_or(0));
        let used = uses(&bytes, begin, self.space.width(), &|place| return self.is_kept_elsewhere(place));
        let handed_on = used.first().map(|one| return one.leads_to);
        let in_table = || return self.addresses(compared, from, to).into_iter().find(|(start, _)| return self.was_own(compared, *start)).map(|(_, leads_to)| return leads_to);
        return vec![Part { from, to, leads_to: handed_on.or_else(in_table), texts: None }];
    }

    /// Whether a place that an instruction names is in a file which is not the program and not the system's.
    /// A size is a number as well, and mostly a round one.
    fn is_kept_elsewhere(&self, place: u64) -> bool
    {
        let mut others = self.space.modules().iter().filter(|module| return module.base != self.module.base && !is_of_system(module));
        return !is_size(place) && others.any(|module| return module.holds(place));
    }

    /// The changed bytes of a part without code. Each text and each address of foreign code is one of its own,
    /// and the others are whole numbers of four bytes.
    fn value_parts(&self, compared: &Compared<'_>, changed: &[(usize, usize)]) -> Vec<Part>
    {
        let step = self.space.width().pointer_bytes();
        let mut parts: Vec<Part> = Vec::new();
        for (from, to) in changed
        {
            // One text or address can have several stretches of changed bytes in it.
            let mut from = differing(compared, parts.last().map_or(*from, |last| return last.to.max(*from)), *to);
            while from < *to
            {
                if let Some((start, end, texts)) = text_around(compared.before, compared.now, from)
                {
                    parts.push(Part { from: start, to: end, leads_to: None, texts: Some(texts) });
                    // What stands behind the end of the text may have changed too, or be as it was.
                    from = differing(compared, end.max(from.saturating_add(1)), *to);
                    continue;
                }
                let next = self.addresses(compared, from, *to).into_iter().next();
                if let Some((start, leads_to)) = next
                {
                    if from < start
                    {
                        parts.push(Part { from: words(compared, from, start).0, to: start, leads_to: None, texts: None });
                    }
                    let end = start.saturating_add(step);
                    parts.push(Part { from: start, to: end, leads_to: Some(leads_to), texts: None });
                    from = differing(compared, end, *to);
                    continue;
                }
                let (from, to) = words(compared, from, *to);
                parts.push(Part { from, to, leads_to: None, texts: None });
                break;
            }
        }
        return parts;
    }

    /// The addresses of foreign code that have one of the bytes `from..to` in them, and where each begins.
    /// A program keeps its addresses at places that their size divides, and other bytes only look like one.
    fn addresses(&self, compared: &Compared<'_>, from: usize, to: usize) -> Vec<(usize, u64)>
    {
        let step = self.space.width().pointer_bytes();
        let size = u64::try_from(step).unwrap_or(8);
        let into = compared.at.saturating_add(u64::try_from(from).unwrap_or(0)).checked_rem(size).unwrap_or(0);
        let first = from.saturating_sub(usize::try_from(into).unwrap_or(0));
        return (first..to).step_by(step).filter_map(|start| {
            let bytes: Option<Vec<u8>> = compared.now.get(start..start.checked_add(step)?)?.iter().copied().collect();
            return Some((start, address(&bytes?).filter(|leads_to| return self.ways.is_foreign_code(*leads_to))?));
        }).collect();
    }

    /// Whether an address of the program itself stood there.
    fn was_own(&self, compared: &Compared<'_>, start: usize) -> bool
    {
        let end = start.saturating_add(self.space.width().pointer_bytes());
        return compared.before.get(start..end).and_then(address).is_some_and(|was| return self.module.holds(was));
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
            for leap in leaps(&bytes, start, self.space.width(), &|leads_to| return self.ways.is_foreign_code(leads_to))
            {
                let own = usize::try_from(leap.at.saturating_sub(start)).unwrap_or(usize::MAX);
                let module = self.ways.reached(leap.leads_to);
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
                        texts: None,
                    });
                }
            }
        }
        return found;
    }
}

const PAGE: usize = 0x1000;
/// Most numbers that a program keeps have so many bytes, and stand where that divides the address.
const WORD: u64 = 4;

/// The bytes `from..to` with the rest of the numbers of four bytes that the first and the last of them are in.
fn words(compared: &Compared<'_>, from: usize, to: usize) -> (usize, usize)
{
    let into = |at: usize| {
        let place = compared.at.saturating_add(u64::try_from(at).unwrap_or(0));
        return place.checked_rem(WORD).and_then(|into| return usize::try_from(into).ok()).unwrap_or(0);
    };
    let word = usize::try_from(WORD).unwrap_or(4);
    let missing = word.saturating_sub(into(to)).checked_rem(word).unwrap_or(0);
    return (from.saturating_sub(into(from)), to.saturating_add(missing).min(compared.before.len()));
}

/// The first of the bytes `from..to` that is not as it was, or `to`.
fn differing(compared: &Compared<'_>, from: usize, to: usize) -> usize
{
    let is_changed = |at: &usize| return compared.now.get(*at).copied().flatten().is_some_and(|now| return compared.before.get(*at) != Some(&now));
    return (from..to).find(is_changed).unwrap_or(to);
}

fn address(bytes: &[u8]) -> Option<u64>
{
    return match Width::of_pointer(bytes.len())?
    {
        Width::Bits32 => bytes.first_chunk().map(|bytes| return u64::from(u32::from_le_bytes(*bytes))),
        Width::Bits64 => bytes.first_chunk().map(|bytes| return u64::from_le_bytes(*bytes)),
    };
}
