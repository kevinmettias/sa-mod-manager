//! Who called whom on the way to a crash, read from the stack of the thread that crashed.
//!
//! A crash often comes to light in the game or in Windows, while the file that brought it about only called there. Each
//! call leaves the place to go back to on the stack, so an address there that follows a call is a step of the way. One
//! that a call from before left behind looks the same, so a step can also be one that was over already.

use super::super::crash_history::CrashedIn;
use super::minidump::{DumpedModule, EXCEPTION_STREAM, MODULE_LIST_STREAM, modules_in, read_bytes, streams_of, u32_at, u64_at};
use sa_mod_manager_machine_code::Width;
use sa_mod_manager_machine_code::image::Image;
use sa_mod_manager_machine_code::reading::{Flow, instructions};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::path::{Path, PathBuf};

const THREAD_LIST_STREAM: u32 = 3;
const SYSTEM_INFO_STREAM: u32 = 7;
const ALL_MEMORY_STREAM: u32 = 9;
const THREAD_ENTRY_BYTES: usize = 48;
const THREAD_LIMIT: u32 = 65_536;
const RANGE_LIMIT: u64 = 4_000_000;
/// A thread has one or two megabytes for its calls, and seldom more.
const MOST_STACK: u64 = 16 * 1024 * 1024;
/// The registers of a thread, by where they are in its record, first the one that says where its stack is.
const REGISTERS_32: [(&str, usize); 9] = [("esp", 0xC4), ("eax", 0xB0), ("ebx", 0xA4), ("ecx", 0xAC), ("edx", 0xA8), ("esi", 0xA0), ("edi", 0x9C), ("ebp", 0xB4), ("eip", 0xB8)];
const REGISTERS_64: [(&str, usize); 17] = [
    ("rsp", 0x98), ("rax", 0x78), ("rbx", 0x90), ("rcx", 0x80), ("rdx", 0x88), ("rsi", 0xA8), ("rdi", 0xB0), ("rbp", 0xA0), ("r8", 0xB8), ("r9", 0xC0), ("r10", 0xC8), ("r11", 0xD0), ("r12", 0xD8), ("r13", 0xE0),
    ("r14", 0xE8), ("r15", 0xF0), ("rip", 0xF8),
];
/// The longest and the shortest call.
const LONGEST_CALL: u64 = 7;
const SHORTEST_CALL: u64 = 2;
/// The longest instruction there is.
const LONGEST_INSTRUCTION: usize = 15;
/// The same place so many times is no way any more, but a round.
const LEAST_ROUNDS: usize = 64;
/// Whoever has used so much of the stack has used it up.
const FULL_STACK: u64 = 900 * 1024;
/// More steps than this tell nobody anything.
const MOST_CALLERS: usize = 200;

/// A place in a file that called on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallPlace
{
    /// The name of the file.
    pub module: String,
    pub offset: u64,
    pub within: CrashedIn,
    /// The mod that brought the file.
    pub of_mod: Option<String>,
}

impl CallPlace
{
    /// The place as those who write mods look it up: `Skylark.exe+0x1b27b9`.
    #[must_use]
    pub fn place(&self) -> String
    {
        return format!("{}+{:#x}", self.module, self.offset);
    }
}

/// Files that called each other again and again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallRing
{
    /// One place in each of the files.
    pub places: Vec<CallPlace>,
    pub times: usize,
    /// They went on until the thread had no room left for another call, which is what crashed it.
    pub has_used_it_up: bool,
}

/// What the thread that crashed was doing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CrashWay
{
    /// The instruction that crashed, `mov eax,[ecx+0x4]`.
    pub instruction: Option<String>,
    pub registers: Vec<(String, u64)>,
    /// The round that it did not get out of. The callers are then those from before it.
    pub ring: Option<CallRing>,
    /// The nearest to the crash first.
    pub callers: Vec<CallPlace>,
    /// Files that may have been on the way as well, but which are gone or have changed since.
    pub unknown: Vec<String>,
}

impl CrashWay
{
    /// The files on the way that are not a part of Windows, each once and with the place nearest to the crash.
    #[must_use]
    pub fn files(&self) -> Vec<&CallPlace>
    {
        let mut names = BTreeSet::new();
        return self.callers.iter().filter(|caller| return caller.within != CrashedIn::Windows && names.insert(caller.module.to_lowercase())).collect();
    }
}

/// How many callers are told in a text.
const TOLD_CALLERS: usize = 40;

impl CrashWay
{
    /// The way as a text for those who look into programs.
    #[must_use]
    pub fn in_lines(&self) -> Vec<String>
    {
        let mut lines: Vec<String> = self.instruction.iter().map(|instruction| return format!("the instruction: {instruction}")).collect();
        lines.extend(self.registers.chunks(5).map(|row| return row.iter().map(|(name, value)| return format!("{name}={value:x}")).collect::<Vec<_>>().join("  ")));
        if let Some(ring) = &self.ring
        {
            let places: Vec<String> = ring.places.iter().map(CallPlace::place).collect();
            let end = if ring.has_used_it_up { ", until the thread had no room left for another call" } else { "" };
            lines.push(format!("called again and again, {} times{end}: {}", ring.times, places.join(" and ")));
        }
        if !self.callers.is_empty()
        {
            lines.push(if self.ring.is_some() { "before that, the nearest first:" } else { "who called, the nearest first (some may have been over already):" }.to_string());
        }
        lines.extend(self.callers.iter().take(TOLD_CALLERS).map(|caller| {
            let of_mod = caller.of_mod.as_ref().map(|id| return format!("  mod {id}")).unwrap_or_default();
            return format!("  {}{of_mod}", caller.place());
        }));
        if self.callers.len() > TOLD_CALLERS
        {
            lines.push(format!("  and {} more", self.callers.len().saturating_sub(TOLD_CALLERS)));
        }
        if !self.unknown.is_empty()
        {
            lines.push(format!("perhaps on the way as well, but gone or changed since: {}", self.unknown.join(", ")));
        }
        return lines;
    }
}

/// Read the way to the crash that a dump records. `whose` tells of a file, by its path and that of the program,
/// what it belongs to.
pub(crate) fn read_way(path: &Path, whose: &dyn Fn(&str, &str) -> CrashedIn) -> Result<CrashWay, String>
{
    let mut file = File::open(path).map_err(|err| return format!("{}: {err}", path.display()))?;
    let (_, streams) = streams_of(&mut file, path)?;
    let begin_of = |kind: u32, what: &str| return streams.get(&kind).copied().ok_or_else(|| return format!("{} records no {what}", path.display()));
    let width = match u32_at(&read_bytes(&mut file, begin_of(SYSTEM_INFO_STREAM, "kind of computer")?, 4)?, 0) & 0xFFFF
    {
        0 => Width::Bits32,
        9 => Width::Bits64,
        other => return Err(format!("{} is of a kind of processor ({other}) that is not known", path.display())),
    };
    // The number of the thread, what happened, and where its registers are.
    let record = read_bytes(&mut file, begin_of(EXCEPTION_STREAM, "exception")?, 168)?;
    let (thread, address, context) = (u32_at(&record, 0), u64_at(&record, 24), u64::from(u32_at(&record, 164)));
    let registers = registers_at(&mut file, context, width)?;
    let modules = modules_in(&mut file, begin_of(MODULE_LIST_STREAM, "loaded files")?)?;
    let top = registers.first().map_or(0, |(_, value)| return *value);
    let (stack_at, stack) = stack_of(&mut file, begin_of(THREAD_LIST_STREAM, "threads")?, thread, top, streams.get(&ALL_MEMORY_STREAM).copied())?;
    let mut files = ModuleFiles { width, modules: &modules, read: BTreeMap::new() };
    let program = modules.first().map(|module| return module.path.clone()).unwrap_or_default();
    let place = |(index, offset): (usize, u64)| -> Option<CallPlace> {
        let module = modules.get(index)?;
        return Some(CallPlace { module: module.name().to_string(), offset, within: whose(&module.path, &program), of_mod: None });
    };
    let mut way = CrashWay { instruction: files.instruction_at(address), registers, ..CrashWay::default() };
    let steps = files.steps(&stack);
    let begins = steps.rounds().map_or(0, |(ring, times, last)| {
        way.ring = Some(CallRing { places: ring.into_iter().filter_map(place).collect(), times, has_used_it_up: stack.len() as u64 >= FULL_STACK && top <= stack_at });
        return last.saturating_add(1);
    });
    way.callers = steps.sure.iter().skip(begins).take(MOST_CALLERS).copied().filter_map(place).collect();
    way.unknown = steps.unknown.into_iter().filter_map(|index| return place((index, 0))).filter(|place| return place.within != CrashedIn::Windows).map(|place| return place.module).collect();
    return Ok(way);
}

fn registers_at(file: &mut File, at: u64, width: Width) -> Result<Vec<(String, u64)>, String>
{
    return if width == Width::Bits32
    {
        let record = read_bytes(file, at, 0xC8)?;
        Ok(REGISTERS_32.iter().map(|(name, place)| return ((*name).to_string(), u64::from(u32_at(&record, *place)))).collect())
    }
    else
    {
        let record = read_bytes(file, at, 0x100)?;
        Ok(REGISTERS_64.iter().map(|(name, place)| return ((*name).to_string(), u64_at(&record, *place))).collect())
    };
}

/// What stands on the stack of a thread from `top` on, and the address of the first byte. A stack that was used up is
/// only there from a little further on.
fn stack_of(file: &mut File, list: u64, thread: u32, top: u64, all_memory: Option<u64>) -> Result<(u64, Vec<u8>), String>
{
    let count = u32_at(&read_bytes(file, list, 4)?, 0);
    if count > THREAD_LIMIT
    {
        return Err(format!("the list of threads declares {count} of them"));
    }
    let entries = read_bytes(file, list.saturating_add(4), (count as usize).saturating_mul(THREAD_ENTRY_BYTES))?;
    let entry = entries.chunks_exact(THREAD_ENTRY_BYTES).find(|entry| return u32_at(entry, 0) == thread).ok_or("the thread that crashed is not in the dump")?;
    let (mut start, mut size, mut place) = (u64_at(entry, 24), u64::from(u32_at(entry, 32)), u64::from(u32_at(entry, 36)));
    if let Some(all) = all_memory.filter(|_| return size == 0 || place == 0)
    {
        // A dump of everything has the stack among the rest.
        (start, size, place) = range_holding(file, all, top)?.ok_or("the stack of the thread is not in the dump")?;
    }
    let skipped = top.saturating_sub(start);
    let length = usize::try_from(size.saturating_sub(skipped).min(MOST_STACK)).map_err(|err| return err.to_string())?;
    return Ok((start.saturating_add(skipped), read_bytes(file, place.saturating_add(skipped), length)?));
}

/// The stretch of memory that holds `address`: where it begins, how long it is, and where it is in the file.
fn range_holding(file: &mut File, list: u64, address: u64) -> Result<Option<(u64, u64, u64)>, String>
{
    let head = read_bytes(file, list, 16)?;
    let (count, mut place) = (u64_at(&head, 0), u64_at(&head, 8));
    if count > RANGE_LIMIT
    {
        return Err(format!("the dump declares {count} stretches of memory"));
    }
    let ranges = read_bytes(file, list.saturating_add(16), usize::try_from(count.saturating_mul(16)).map_err(|err| return err.to_string())?)?;
    for range in ranges.chunks_exact(16)
    {
        let (start, size) = (u64_at(range, 0), u64_at(range, 8));
        if address.checked_sub(start).is_some_and(|into| return into < size)
        {
            return Ok(Some((start, size, place)));
        }
        place = place.saturating_add(size);
    }
    return Ok(None);
}

/// A module by its number, and a place in it.
type Step = (usize, u64);

/// What the stack holds.
#[derive(Default)]
struct Steps
{
    /// Places that follow a call, the nearest to the crash first.
    sure: Vec<Step>,
    /// Modules that the stack points into, but whose files are not there to look.
    unknown: BTreeSet<usize>,
}

impl Steps
{
    /// The steps that come again and again, one for each file, how often, and where the last of them is.
    fn rounds(&self) -> Option<(Vec<Step>, usize, usize)>
    {
        let mut times: BTreeMap<Step, usize> = BTreeMap::new();
        self.sure.iter().for_each(|step| {
            let count = times.entry(*step).or_default();
            *count = count.saturating_add(1);
        });
        let most = times.values().copied().max().filter(|most| return *most >= LEAST_ROUNDS)?;
        let is_of_it = |step: &Step| return times.get(step).is_some_and(|count| return count.saturating_mul(2) >= most);
        let last = self.sure.iter().rposition(is_of_it)?;
        let mut seen = BTreeSet::new();
        let ring = self.sure.iter().filter(|step| return is_of_it(step) && seen.insert(step.0)).copied().collect();
        return Some((ring, most, last));
    }
}

/// The files of the modules, each read when it is asked for.
struct ModuleFiles<'dump>
{
    width: Width,
    modules: &'dump [DumpedModule],
    /// Nothing for one that is gone, or is another version than the one that was loaded.
    read: BTreeMap<usize, Option<(Vec<u8>, Image)>>,
}

impl ModuleFiles<'_>
{
    fn steps(&mut self, stack: &[u8]) -> Steps
    {
        let bytes = self.width.pointer_bytes();
        let modules = self.modules;
        let mut order: Vec<usize> = (0..modules.len()).collect();
        order.sort_by_key(|index| return modules.get(*index).map(|module| return module.base));
        let mut known: BTreeMap<u64, Option<Step>> = BTreeMap::new();
        let mut steps = Steps::default();
        for word in stack.chunks_exact(bytes)
        {
            let address = if bytes == 4 { u64::from(u32_at(word, 0)) } else { u64_at(word, 0) };
            let step = *known.entry(address).or_insert_with(|| {
                let next = order.partition_point(|index| return modules.get(*index).is_some_and(|module| return module.base <= address));
                let index = *order.get(next.checked_sub(1)?)?;
                let module = modules.get(index).filter(|module| return module.holds(address))?;
                match self.follows_a_call(index, address)
                {
                    None =>
                    {
                        steps.unknown.insert(index);
                        return None;
                    }
                    Some(is_so) => return is_so.then(|| return (index, address.saturating_sub(module.base))),
                }
            });
            steps.sure.extend(step);
        }
        return steps;
    }

    /// Whether the instruction before this address is a call. Nothing when the file cannot tell.
    fn follows_a_call(&mut self, index: usize, address: u64) -> Option<bool>
    {
        let width = self.width;
        let base = self.modules.get(index)?.base;
        let (file, image) = self.file(index)?;
        let in_file = image.base.saturating_add(address.saturating_sub(base));
        if !image.section_at(in_file).is_some_and(|section| return section.is_code)
        {
            return Some(false);
        }
        let Some(end) = image.place_of(in_file).and_then(|end| return usize::try_from(end).ok()) else
        {
            return Some(false);
        };
        return Some((SHORTEST_CALL..=LONGEST_CALL).any(|length| {
            let start = end.saturating_sub(usize::try_from(length).unwrap_or(0));
            let read = instructions(file.get(start..end).unwrap_or_default(), in_file.saturating_sub(length), width, 1);
            return read.first().is_some_and(|first| return first.flow == Flow::Call && first.bytes.len() as u64 == length);
        }));
    }

    fn instruction_at(&mut self, address: u64) -> Option<String>
    {
        let width = self.width;
        let index = self.modules.iter().position(|module| return module.holds(address))?;
        let base = self.modules.get(index)?.base;
        let (file, image) = self.file(index)?;
        let in_file = image.base.saturating_add(address.saturating_sub(base));
        let start = usize::try_from(image.place_of(in_file)?).ok()?;
        let bytes = file.get(start..start.saturating_add(LONGEST_INSTRUCTION).min(file.len()))?;
        return instructions(bytes, address, width, 1).into_iter().next().map(|instruction| return instruction.text);
    }

    fn file(&mut self, index: usize) -> Option<&(Vec<u8>, Image)>
    {
        let module = self.modules.get(index)?;
        let width = self.width;
        return self.read.entry(index).or_insert_with(|| {
            let file = std::fs::read(as_seen_from_here(&module.path, width)).ok()?;
            let image = Image::of(&file).filter(|image| return image.width == width)?;
            let stamp = u32_at(&file, (u32_at(&file, 0x3C) as usize).saturating_add(8));
            return (stamp == module.stamp).then_some((file, image));
        }).as_ref();
    }
}

/// Windows shows a program of 32 bits another folder under the name `System32` than it shows this one.
fn as_seen_from_here(path: &str, width: Width) -> PathBuf
{
    const SYSTEM: &str = "\\system32\\";
    if width == Width::Bits32
        && let Some(at) = path.to_ascii_lowercase().find(SYSTEM)
        && let (Some(before), Some(after)) = (path.get(..at), path.get(at.saturating_add(SYSTEM.len())..))
    {
        let other = PathBuf::from(format!("{before}\\SysWOW64\\{after}"));
        if other.is_file()
        {
            return other;
        }
    }
    return PathBuf::from(path);
}

#[cfg(test)]
mod tests;
