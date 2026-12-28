//! What stands behind the word of an instruction: registers, numbers and places in memory.

use super::Naming;
use crate::Width;
use iced_x86::Register;
use std::collections::HashMap;
use std::sync::OnceLock;

/// What a number without a mark is. The scripts of memory tools write hex without one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlainNumbers
{
    Decimal,
    Hex,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Operand
{
    Register(Register),
    Number(i128),
    Memory(Memory),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Memory
{
    pub(super) segment: Register,
    pub(super) base: Register,
    pub(super) index: Register,
    pub(super) scale: u32,
    pub(super) place: u64,
    /// How much is read or written, where the text says so.
    pub(super) bytes: Option<usize>,
}

impl Memory
{
    pub(super) fn has_registers(&self) -> bool
    {
        return self.base != Register::None || self.index != Register::None;
    }
}

fn register(name: &str) -> Option<Register>
{
    static REGISTERS: OnceLock<HashMap<String, Register>> = OnceLock::new();
    let registers = REGISTERS.get_or_init(|| {
        let named = Register::values().filter(|register| return *register != Register::None);
        return named.map(|register| return (format!("{register:?}").to_ascii_lowercase(), register)).collect();
    });
    let name: String = name.trim().to_ascii_lowercase().chars().filter(|character| return !matches!(character, '(' | ')')).collect();
    return registers.get(if name == "st" { "st0" } else { name.as_str() }).copied();
}

pub(super) fn parse(text: &str, width: Width, naming: &Naming) -> Result<Vec<Operand>, String>
{
    if text.is_empty()
    {
        return Ok(Vec::new());
    }
    return text.split(',').map(|part| return operand(part.trim(), width, naming)).collect();
}

/// How much memory `dword ptr` and the like mean, and what is behind that.
fn memory_width(text: &str) -> (Option<usize>, &str)
{
    let lower = text.to_ascii_lowercase();
    for (word, bytes) in [("byte", 1), ("word", 2), ("dword", 4), ("fword", 6), ("qword", 8), ("mmword", 8), ("tbyte", 10), ("xmmword", 16), ("ymmword", 32), ("oword", 16)]
    {
        if lower.starts_with(word)
        {
            let rest = text.get(word.len()..).unwrap_or_default().trim_start();
            let is_ptr = rest.get(..3).is_some_and(|next| return next.eq_ignore_ascii_case("ptr"));
            let rest = if is_ptr { rest.get(3..).unwrap_or_default().trim_start() } else { rest };
            if is_ptr || rest.starts_with('[')
            {
                return (Some(bytes), rest);
            }
        }
    }
    return (None, text);
}

fn operand(text: &str, width: Width, naming: &Naming) -> Result<Operand, String>
{
    if text.is_empty()
    {
        return Err("something is missing beside a comma".to_string());
    }
    if let Some(register) = register(text)
    {
        return Ok(Operand::Register(register));
    }
    let (bytes, rest) = memory_width(text);
    // `fs:[0]` and `[fs:0]` are the same.
    let (outer, rest) = match rest.split_once(':').filter(|(before, _)| return !before.contains('['))
    {
        Some((segment, rest)) if register(segment).is_some_and(Register::is_segment_register) => (register(segment), rest.trim()),
        _ => (None, rest),
    };
    if let Some(inside) = rest.strip_prefix('[')
    {
        let inside = inside.strip_suffix(']').ok_or_else(|| return format!("`{text}` has no closing bracket"))?;
        let (segment, inside) = match inside.split_once(':')
        {
            Some((segment, rest)) => (Some(register(segment).ok_or_else(|| return format!("`{segment}` is no register"))?), rest),
            None => (outer, inside),
        };
        let mut memory = memory(inside, width, naming)?;
        memory.bytes = bytes;
        memory.segment = segment.unwrap_or(Register::None);
        return Ok(Operand::Memory(memory));
    }
    let sum = Sum::parse(rest, naming)?;
    return if sum.registers.is_empty() { Ok(Operand::Number(sum.number)) } else { Err(format!("`{text}` needs brackets around it")) };
}

fn memory(text: &str, width: Width, naming: &Naming) -> Result<Memory, String>
{
    let sum = Sum::parse(text, naming)?;
    let mut memory = Memory { segment: Register::None, base: Register::None, index: Register::None, scale: 1, place: 0, bytes: None };
    for (register, scale) in sum.registers
    {
        let takes_base = scale == 1 && memory.base == Register::None;
        // The stack register can only be the one that is not multiplied.
        let is_swapped = scale == 1 && memory.index == Register::None && matches!(register, Register::ESP | Register::RSP);
        if takes_base
        {
            memory.base = register;
        }
        else if is_swapped
        {
            memory.index = memory.base;
            memory.base = register;
        }
        else if memory.index == Register::None && matches!(scale, 1 | 2 | 4 | 8)
        {
            memory.index = register;
            memory.scale = scale;
        }
        else
        {
            return Err(format!("`[{text}]` has more registers than an instruction can add up, or multiplies one by something else than 2, 4 or 8"));
        }
    }
    let raw = u64::from_le_bytes(sum.number.to_le_bytes().first_chunk().copied().unwrap_or_default());
    memory.place = if width == Width::Bits32 { raw & u64::from(u32::MAX) } else { raw };
    // The writer looks at the sign to see whether one byte is enough.
    if width == Width::Bits32 && memory.has_registers()
    {
        let [first, second, third, fourth, ..] = memory.place.to_le_bytes();
        memory.place = i64::from(i32::from_le_bytes([first, second, third, fourth])).cast_unsigned();
    }
    return Ok(memory);
}

/// Numbers, names and registers added up.
#[derive(Default)]
struct Sum
{
    number: i128,
    registers: Vec<(Register, u32)>,
}

impl Sum
{
    fn parse(text: &str, naming: &Naming) -> Result<Self, String>
    {
        let mut sum = Self::default();
        let mut term = String::new();
        let mut is_minus = false;
        let mut has_any = false;
        for character in text.chars().chain(['+'])
        {
            if !matches!(character, '+' | '-')
            {
                term.push(character);
                continue;
            }
            let own = std::mem::take(&mut term);
            if !own.trim().is_empty()
            {
                sum.add(own.trim(), is_minus, naming)?;
                has_any = true;
                is_minus = false;
            }
            is_minus ^= character == '-';
        }
        return if has_any { Ok(sum) } else { Err(format!("`{text}` is nothing that an instruction could use")) };
    }

    fn add(&mut self, term: &str, is_minus: bool, naming: &Naming) -> Result<(), String>
    {
        let (left, right) = term.split_once('*').map_or((term, None), |(left, right)| return (left.trim(), Some(right.trim())));
        let factors = match (register(left), right)
        {
            (Some(register), None) => Some((register, 1)),
            (Some(register), Some(scale)) => Some((register, number(scale, naming)?)),
            (None, Some(name)) if register(name).is_some() => register(name).zip(Some(number(left, naming)?)),
            _ => None,
        };
        if let Some((register, scale)) = factors
        {
            if is_minus
            {
                return Err(format!("`{term}` is a register, and those can only be added"));
            }
            self.registers.push((register, u32::try_from(scale).unwrap_or(0)));
            return Ok(());
        }
        let value = match right
        {
            Some(right) => number(left, naming)?.saturating_mul(number(right, naming)?),
            None => number(left, naming)?,
        };
        self.number = if is_minus { self.number.saturating_sub(value) } else { self.number.saturating_add(value) };
        return Ok(());
    }
}

/// `0x1F`, `$1F`, `1Fh`, `#31`, `(float)1.5`, a name, or a number without a mark.
fn number(text: &str, naming: &Naming) -> Result<i128, String>
{
    let text = text.trim();
    let refused = || return format!("`{text}` is neither a number nor a name that is known");
    if let Some((kind, rest)) = text.strip_prefix('(').and_then(|text| return text.split_once(')'))
    {
        let rest = rest.trim();
        return match kind.trim().to_ascii_lowercase().as_str()
        {
            "float" => rest.parse::<f32>().map(|number| return i128::from(number.to_bits())).map_err(|_| return refused()),
            "double" => rest.parse::<f64>().map(|number| return i128::from(number.to_bits())).map_err(|_| return refused()),
            "int" => rest.parse().map_err(|_| return refused()),
            _ => Err(refused()),
        };
    }
    let lower = text.to_ascii_lowercase();
    let is_number_like = lower.starts_with(|first: char| return first.is_ascii_digit());
    let marked = lower.strip_prefix("0x").or_else(|| return lower.strip_prefix('$')).or_else(|| return lower.strip_suffix('h').filter(|_| return is_number_like));
    if let Some(digits) = marked
    {
        return i128::from_str_radix(digits, 16).map_err(|_| return refused());
    }
    if let Some(digits) = lower.strip_prefix('#')
    {
        return digits.parse().map_err(|_| return refused());
    }
    if let Some(place) = (naming.place_of)(text)
    {
        return Ok(i128::from(place));
    }
    let radix = if naming.numbers == PlainNumbers::Hex { 16 } else { 10 };
    return i128::from_str_radix(&lower, radix).map_err(|_| return refused());
}
