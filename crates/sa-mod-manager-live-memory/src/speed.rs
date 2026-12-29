//! How fast time goes for a program. A program asks the system for the time through a table of
//! addresses in its own memory. The entries for the clocks are pointed at a little code that asks the
//! real clock and lets less or more time go by than did. No code of the program or of the system is
//! changed, and a change of the speed never lets a clock jump.

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

use crate::place::Names;
use crate::script::{Applied, switch_on};
use crate::space::{Module, Space};
use sa_mod_manager_machine_code::Width;
use std::fmt::Write;

/// The name of the factor, in units of 1/65536.
const FACTOR: &str = "speed_factor";
const ONE: f64 = 65536.0;

pub const SLOWEST: f64 = 0.01;
pub const FASTEST: f64 = 100.0;

/// A table of imports has fewer entries than this; more is something else that was read as one.
const MOST_ENTRIES: u64 = 8192;
const LONGEST_NAME: usize = 64;

/// How a clock of the system tells the time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Clock
{
    /// Into the place it is told.
    Into,
    /// As a number of 32 bits, which begins again at 0 after some weeks.
    Short,
    Long,
}

fn clock_of(name: &[u8]) -> Option<Clock>
{
    return match name
    {
        b"QueryPerformanceCounter" => Some(Clock::Into),
        b"GetTickCount" | b"timeGetTime" => Some(Clock::Short),
        b"GetTickCount64" => Some(Clock::Long),
        _ => None,
    };
}

/// An entry in the table of a module, and the clock it leads to now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Asked
{
    entry: u64,
    clock: Clock,
    leads_to: u64,
}

fn number(space: &dyn Space, at: u64) -> Option<u64>
{
    let bytes = space.bytes(at, 4)?;
    return bytes.first_chunk().map(|bytes| return u64::from(u32::from_le_bytes(*bytes)));
}

/// The text at `at`, up to its zero.
fn name_at(space: &dyn Space, at: u64) -> Vec<u8>
{
    let mut name = vec![0; LONGEST_NAME];
    // A name may stand right before the end of a stretch, so it is read as far as it goes.
    while !name.is_empty() && !space.read(at, &mut name)
    {
        name.truncate(name.len().checked_div(2).unwrap_or(0));
    }
    let end = name.iter().position(|letter| return *letter == 0).unwrap_or(0);
    name.truncate(end);
    return name;
}

/// Every clock that a module asks for.
fn clocks_of(space: &dyn Space, module: &Module) -> Option<Vec<Asked>>
{
    let (step, directories, by_number) = match space.width()
    {
        Width::Bits32 => (4, 0x60_u64, 1_u64 << 31),
        Width::Bits64 => (8, 0x70, 1 << 63),
    };
    let on = |from: u64, offset: u64| return from.saturating_add(offset);
    let header = on(module.base, number(space, on(module.base, 0x3C))?);
    // The second directory behind the optional header is the one of the imports.
    let mut library = on(module.base, number(space, on(header, 0x18_u64.saturating_add(directories).saturating_add(8)))?);
    let mut clocks = Vec::new();
    for _ in 0..MOST_ENTRIES
    {
        let (names, entries) = (number(space, library)?, number(space, on(library, 0x10))?);
        if entries == 0
        {
            break;
        }
        library = on(library, 20);
        if names == 0
        {
            // Without names nothing says which entry is which.
            continue;
        }
        for index in 0..MOST_ENTRIES
        {
            let offset = index.saturating_mul(step);
            let Some(name) = space.pointer(on(on(module.base, names), offset)).filter(|name| return *name != 0) else
            {
                break;
            };
            if name & by_number != 0
            {
                continue;
            }
            // Two bytes before the name are a hint for the loader.
            let Some(clock) = clock_of(&name_at(space, on(on(module.base, name), 2))) else
            {
                continue;
            };
            let entry = on(on(module.base, entries), offset);
            if let Some(leads_to) = space.pointer(entry)
            {
                clocks.push(Asked { entry, clock, leads_to });
            }
        }
    }
    return Some(clocks);
}

/// The lines that wait until no other thread is at the same clock, and that begin it where the real one is.
const ENTER: &str = "speed_wait#:
mov ecx,1
xchg ecx,[speed_state#]
test ecx,ecx
jne speed_wait#
cmp dword ptr [speed_state#+4],0
jne speed_go#
mov dword ptr [speed_state#+4],1
";

/// 64 bits: the real time is in `r8`, and the one to tell comes out in `rax`.
fn turn_long(clock: Clock) -> String
{
    let gone_by = if clock == Clock::Short { "mov ecx,r8d\nsub ecx,dword ptr [speed_state#+8]\nmovsxd rcx,ecx\n" } else { "mov rcx,r8\nsub rcx,[speed_state#+8]\n" };
    return format!(
        "{ENTER}mov [speed_state#+8],r8
mov rcx,r8
shl rcx,10
mov [speed_state#+10],rcx
speed_go#:
{gone_by}test rcx,rcx
js speed_same#
mov [speed_state#+8],r8
mov edx,[speed_factor]
imul rcx,rdx
add [speed_state#+10],rcx
speed_same#:
mov rax,[speed_state#+10]
mov dword ptr [speed_state#],0
shr rax,10
"
    );
}

/// 32 bits: the real time is in `esi:ebx`, and the one to tell comes out in `edx:eax`.
fn turn_short(clock: Clock) -> String
{
    let gone_by = if clock == Clock::Short { "xor edx,edx\nsub eax,[speed_state#+8]\n" } else { "mov edx,esi\nsub eax,[speed_state#+8]\nsbb edx,[speed_state#+C]\n" };
    return format!(
        "{ENTER}mov [speed_state#+8],ebx
mov [speed_state#+C],esi
mov eax,ebx
mov edx,esi
shld edx,eax,10
shl eax,10
mov [speed_state#+10],eax
mov [speed_state#+14],edx
speed_go#:
mov eax,ebx
{gone_by}js speed_same#
mov [speed_state#+8],ebx
mov [speed_state#+C],esi
mov ecx,edx
mul dword ptr [speed_factor]
imul ecx,[speed_factor]
add edx,ecx
add [speed_state#+10],eax
adc [speed_state#+14],edx
speed_same#:
mov eax,[speed_state#+10]
mov edx,[speed_state#+14]
mov dword ptr [speed_state#],0
shrd eax,edx,10
shr edx,10
"
    );
}

/// The code that stands in for one clock. `#` is its number.
fn stand_in(width: Width, clock: Clock) -> String
{
    let (before, turn, after) = match (width, clock)
    {
        (Width::Bits64, Clock::Into) => (
            "push rbx\nmov rbx,rcx\nsub rsp,20\ncall qword ptr [speed_state#+18]\nadd rsp,20\nmov r8,[rbx]\n",
            turn_long(clock),
            "mov [rbx],rax\npop rbx\nmov eax,1\nret\n",
        ),
        (Width::Bits64, Clock::Short) => ("sub rsp,28\ncall qword ptr [speed_state#+18]\nadd rsp,28\nmov r8d,eax\n", turn_long(clock), "ret\n"),
        (Width::Bits64, Clock::Long) => ("sub rsp,28\ncall qword ptr [speed_state#+18]\nadd rsp,28\nmov r8,rax\n", turn_long(clock), "ret\n"),
        (Width::Bits32, Clock::Into) => (
            "push ebx\npush esi\npush edi\nmov edi,[esp+10]\npush edi\ncall dword ptr [speed_state#+18]\nmov ebx,[edi]\nmov esi,[edi+4]\n",
            turn_short(clock),
            "mov [edi],eax\nmov [edi+4],edx\npop edi\npop esi\npop ebx\nmov eax,1\nret 4\n",
        ),
        (Width::Bits32, Clock::Short) => (
            "push ebx\npush esi\ncall dword ptr [speed_state#+18]\nmov ebx,eax\nxor esi,esi\n",
            turn_short(clock),
            "pop esi\npop ebx\nret\n",
        ),
        (Width::Bits32, Clock::Long) => (
            "push ebx\npush esi\ncall dword ptr [speed_state#+18]\nmov ebx,eax\nmov esi,edx\n",
            turn_short(clock),
            "pop esi\npop ebx\nret\n",
        ),
    };
    return format!("speed_stand_in#:\n{before}{turn}{after}");
}

/// The script that puts the stand-ins there and points the entries at them.
fn script(width: Width, asked: &[Asked]) -> Result<String, std::fmt::Error>
{
    let mut clocks: Vec<(Clock, u64)> = Vec::new();
    for asked in asked
    {
        if !clocks.contains(&(asked.clock, asked.leads_to))
        {
            clocks.push((asked.clock, asked.leads_to));
        }
    }
    let word = if width == Width::Bits64 { "dq" } else { "dd" };
    let mut text = format!("[ENABLE]\nalloc(speed_code,1000)\nlabel({FACTOR})\nregistersymbol({FACTOR})\n");
    for index in 0..clocks.len()
    {
        for name in ["state", "stand_in", "wait", "go", "same"]
        {
            writeln!(text, "label(speed_{name}{index})")?;
        }
    }
    write!(text, "speed_code:\n{FACTOR}:\ndq 10000\n")?;
    for (index, (_, leads_to)) in clocks.iter().enumerate()
    {
        write!(text, "speed_state{index}:\ndq 0\ndq 0\ndq 0\ndq {leads_to:X}\n")?;
    }
    for (index, (clock, _)) in clocks.iter().enumerate()
    {
        text.push_str(&stand_in(width, *clock).replace('#', &index.to_string()));
    }
    for asked in asked
    {
        let index = clocks.iter().position(|clock| return *clock == (asked.clock, asked.leads_to)).unwrap_or(0);
        write!(text, "{:X}:\n{word} speed_stand_in{index}\n", asked.entry)?;
    }
    return Ok(text);
}

/// Put the speed of the clocks that `modules` ask for in the hands of [`set_factor`]. Time goes as fast as
/// before until that is called. It stays there until the program ends: a thread of it could be in the
/// middle of that code at any time.
///
/// # Errors
/// When none of the modules asks for a clock, or the program cannot be changed.
pub fn take_clocks(space: &dyn Space, modules: &[Module]) -> Result<Applied, String>
{
    let asked: Vec<Asked> = modules.iter().filter_map(|module| return clocks_of(space, module)).flatten().collect();
    if asked.is_empty()
    {
        return Err("this game asks for the time in a way that is not known here, so its speed cannot be changed".to_string());
    }
    let script = script(space.width(), &asked).map_err(|err| return err.to_string())?;
    return switch_on(space, &script, &Names::new());
}

fn factor_at(taken: &Applied) -> Result<u64, String>
{
    return taken.shared.get(FACTOR).copied().ok_or_else(|| return "the speed of this game was not taken over".to_string());
}

/// Whether time can go `factor` times as fast.
///
/// # Errors
/// When it is too slow or too fast.
pub fn check_factor(factor: f64) -> Result<(), String>
{
    if !(SLOWEST..=FASTEST).contains(&factor)
    {
        return Err(format!("the speed has to be between {SLOWEST} and {FASTEST}; 1 is the usual one"));
    }
    return Ok(());
}

/// Let time go `factor` times as fast as it does.
///
/// # Errors
/// When the factor is out of reach, or the program cannot be changed.
pub fn set_factor(space: &dyn Space, taken: &Applied, factor: f64) -> Result<(), String>
{
    check_factor(factor)?;
    // cast: allow the factor is checked to be small and above zero
    let units = (factor * ONE).round() as u32;
    return space.write(factor_at(taken)?, &units.to_le_bytes());
}

/// How fast time goes now.
#[must_use]
pub fn factor(space: &dyn Space, taken: &Applied) -> Option<f64>
{
    // cast: allow a number of 32 bits fits in a double whole
    return number(space, factor_at(taken).ok()?).map(|units| return units as f64 / ONE);
}
