//! Where something is in a program, in a way that still holds after a restart: counted
//! from a module, and through the pointers on the way.

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

use crate::space::Space;
use std::collections::BTreeMap;
use std::fmt;

/// The word for the program itself, whatever its file is called.
pub const MAIN: &str = "main";

/// Below this no program keeps anything: a pointer that is not set yet.
const FIRST_PLACE: u64 = 0x1_0000;

/// Places that a script or a person gave a name.
pub type Names = BTreeMap<String, u64>;

/// What a place is counted from.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Start
{
    /// Always the same address.
    Fixed,
    /// A module, by its name, or `main` for the program.
    Module(String),
    /// A name of [`Names`].
    Named(String),
}

/// `[[game.exe+0x77CD98]+0x14]+0x30`: from the start on, and for each step the pointer
/// that stands there, that many bytes on.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Place
{
    pub start: Start,
    pub offset: i64,
    pub steps: Vec<i64>,
}

impl Place
{
    #[must_use]
    pub fn fixed(at: u64) -> Self
    {
        return Self { start: Start::Fixed, offset: at.cast_signed(), steps: Vec::new() };
    }

    /// The place as it is best written down: counted from the module it lies in.
    #[must_use]
    pub fn of(space: &dyn Space, at: u64) -> Self
    {
        let modules = space.modules();
        let Some(index) = modules.iter().position(|module| return module.holds(at)) else
        {
            return Self::fixed(at);
        };
        let module = modules.get(index);
        let base = module.map_or(0, |module| return module.base);
        let name = if index == 0 { MAIN.to_string() } else { module.map_or_default(|module| return module.name.clone()) };
        return Self { start: Start::Module(name), offset: at.saturating_sub(base).cast_signed(), steps: Vec::new() };
    }

    /// Where it is now. `None` while a module or a pointer on the way is not there.
    #[must_use]
    pub fn find(&self, space: &dyn Space, names: &Names) -> Option<u64>
    {
        let start = match &self.start
        {
            Start::Fixed => 0,
            Start::Module(name) if name == MAIN => space.modules().first()?.base,
            Start::Module(name) => space.module(name)?.base,
            Start::Named(name) => *names.get(name)?,
        };
        let mut at = start.checked_add_signed(self.offset)?;
        for step in &self.steps
        {
            at = space.pointer(at).filter(|pointer| return *pointer >= FIRST_PLACE)?.checked_add_signed(*step)?;
        }
        return Some(at);
    }

    /// Read a place as people write it. Numbers are hex, as memory tools have them.
    ///
    /// # Errors
    /// When it is none.
    pub fn parse(text: &str) -> Result<Self, String>
    {
        let refused = |why: &str| return format!("`{text}` is no place in a program: {why}");
        let mut rest = text.trim();
        let depth = rest.chars().take_while(|character| return *character == '[').count();
        rest = rest.get(depth..).unwrap_or_default();
        let mut levels = rest.split(']');
        let (start, offset) = parse_start(levels.next().unwrap_or_default()).map_err(|why| return refused(&why))?;
        let steps: Vec<i64> = levels.map(parse_step).collect::<Result<_, _>>().map_err(|why| return refused(&why))?;
        if steps.len() != depth
        {
            return Err(refused("its brackets do not match"));
        }
        return Ok(Self { start, offset, steps });
    }
}

/// `game.exe+1234`, `"my game.exe"+1234`, `health+4`, `B7CE50`
fn parse_start(text: &str) -> Result<(Start, i64), String>
{
    let text = text.trim();
    let (name, rest) = match text.strip_prefix('"').and_then(|text| return text.split_once('"'))
    {
        Some((name, rest)) => (name, rest),
        None => split_at_sign(text),
    };
    if name.is_empty()
    {
        return Err("it is empty".to_string());
    }
    if let Some((_, behind)) = name.split_once('+').filter(|_| return !text.starts_with('"'))
    {
        return Err(format!("`{}` is no number in hex", behind.trim()));
    }
    let offset = parse_step(rest)?;
    if !text.starts_with('"')
        && let Ok(number) = parse_hex(name)
    {
        return Ok((Start::Fixed, number.saturating_add(offset)));
    }
    let is_file = name.rsplit_once('.').is_some_and(|(_, extension)| return extension.len() <= 4 && !extension.contains(' '));
    let start = if is_file || name == MAIN { Start::Module(name.to_string()) } else { Start::Named(name.to_string()) };
    return Ok((start, offset));
}

/// A name may have a `-` in it, so only one before a number counts.
fn split_at_sign(text: &str) -> (&str, &str)
{
    let is_sign = |(at, character): &(usize, char)| {
        let behind = text.get(at.saturating_add(1)..).unwrap_or_default();
        return *at > 0 && matches!(character, '+' | '-') && parse_step(&format!("+{}", behind.trim())).is_ok();
    };
    let at = text.char_indices().find(is_sign).map_or(text.len(), |(at, _)| return at);
    let (name, rest) = text.split_at(at);
    return (name.trim(), rest);
}

/// `+14`, `-8+4`, or nothing.
fn parse_step(text: &str) -> Result<i64, String>
{
    let mut sum = 0_i64;
    let close: String = text.split_whitespace().collect();
    let spaced = close.replace('+', " +").replace('-', " -");
    for part in spaced.split_whitespace()
    {
        let (is_minus, digits) = match (part.strip_prefix('-'), part.strip_prefix('+'))
        {
            (Some(digits), _) => (true, digits),
            (_, Some(digits)) => (false, digits),
            _ => return Err(format!("`{part}` stands where `+` or `-` was expected")),
        };
        let number = parse_hex(digits)?;
        sum = if is_minus { sum.saturating_sub(number) } else { sum.saturating_add(number) };
    }
    return Ok(sum);
}

fn parse_hex(text: &str) -> Result<i64, String>
{
    let text = text.trim();
    let digits = text.strip_prefix("0x").or_else(|| return text.strip_prefix("0X")).or_else(|| return text.strip_prefix('$')).unwrap_or(text);
    let is_plain = digits.bytes().all(|byte| return byte.is_ascii_hexdigit());
    let number = u64::from_str_radix(digits, 16).ok().filter(|_| return is_plain);
    return number.map(u64::cast_signed).ok_or_else(|| return format!("`{text}` is no number in hex"));
}

/// `+0x14`, `-0x8`, and nothing for none.
fn signed_hex(number: i64) -> String
{
    return match number
    {
        0 => String::new(),
        number if number < 0 => format!("-0x{:X}", number.unsigned_abs()),
        number => format!("+0x{number:X}"),
    };
}

impl fmt::Display for Place
{
    fn fmt(&self, into: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        write!(into, "{}", "[".repeat(self.steps.len()))?;
        match &self.start
        {
            Start::Fixed => write!(into, "0x{:X}", self.offset)?,
            Start::Module(name) if name.contains([' ', '+', '-']) => write!(into, "\"{name}\"{}", signed_hex(self.offset))?,
            Start::Module(name) | Start::Named(name) => write!(into, "{name}{}", signed_hex(self.offset))?,
        }
        for step in &self.steps
        {
            write!(into, "]{}", signed_hex(*step))?;
        }
        return Ok(());
    }
}
