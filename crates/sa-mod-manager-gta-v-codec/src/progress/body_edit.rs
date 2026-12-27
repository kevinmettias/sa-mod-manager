//! A decrypted body being changed: values are found by name, read with the
//! changes made so far, and collected as the words to write.

use std::collections::BTreeMap;

use super::{Instance, ScriptBlock, WIDE_BITS, WIDE_STAT, WIDE_STAT_SIZE, WORD_BITS};
use super::{float_stat_offset, int_stat_offset, stat_offset};
use crate::pso::{Container, KIND_FLOAT, KIND_INT};
use crate::read_u32_be;

/// What a change gives, or why it cannot be made, in words for the player.
pub(super) type Outcome<Value = ()> = Result<Value, String>;

/// One 32-bit word to write into the decrypted body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Write
{
    pub(crate) at: usize,
    pub(crate) word: u32,
}

pub(super) struct BodyEdit<'c, 'a>
{
    pub(super) container: &'c Container<'a>,
    script: Instance<'c, 'a>,
    written: BTreeMap<usize, u32>,
}

impl<'c, 'a> BodyEdit<'c, 'a>
{
    /// `None` when the save holds no script block.
    pub(super) fn new(container: &'c Container<'a>) -> Option<Self>
    {
        let script = ScriptBlock::find(container)?;
        return Some(Self { container, script, written: BTreeMap::new() });
    }

    pub(super) fn into_writes(self) -> Vec<Write>
    {
        return self.written.into_iter().map(|(at, word)| return Write { at, word }).collect();
    }

    pub(super) fn word(&self, at: usize) -> Outcome<u32>
    {
        let held = self.written.get(&at).copied();
        return held
            .or_else(|| return read_u32_be(self.container.body(), at))
            .ok_or_else(|| return "the save ends before a value it names".to_owned());
    }

    pub(super) fn write(&mut self, at: usize, word: u32)
    {
        self.written.insert(at, word);
    }

    /// Where the script value at the end of `path` is: the groups it is in, and
    /// its own name.
    fn place(&self, path: &[&str], kind: u8) -> Outcome<usize>
    {
        let missing = || return not_recorded(path.last().copied().unwrap_or_default());
        let (name, groups) = path.split_last().ok_or_else(missing)?;
        let mut group = None;
        for part in groups
        {
            let inside = group.as_ref().unwrap_or(&self.script).structure(part);
            group = Some(inside.ok_or_else(missing)?);
        }
        let (_, at) = group
            .as_ref()
            .unwrap_or(&self.script)
            .member(name, kind)
            .ok_or_else(missing)?;
        return Ok(at);
    }

    pub(super) fn int(&self, path: &[&str]) -> Outcome<i32>
    {
        return self.word(self.place(path, KIND_INT)?).map(u32::cast_signed);
    }

    pub(super) fn set_int(&mut self, path: &[&str], value: i32) -> Outcome
    {
        let at = self.place(path, KIND_INT)?;
        self.write(at, value.cast_unsigned());
        return Ok(());
    }

    pub(super) fn float(&self, path: &[&str]) -> Outcome<f32>
    {
        return self.word(self.place(path, KIND_FLOAT)?).map(f32::from_bits);
    }

    pub(super) fn set_float(&mut self, path: &[&str], value: f32) -> Outcome
    {
        let at = self.place(path, KIND_FLOAT)?;
        self.write(at, value.to_bits());
        return Ok(());
    }

    /// Set or clear one bit of a script number.
    pub(super) fn set_bit(&mut self, path: &[&str], bit: u32, on: bool) -> Outcome
    {
        let word = with_bit(self.int(path)?.cast_unsigned(), bit, on)?;
        return self.set_int(path, word.cast_signed());
    }

    pub(super) fn stat(&self, name: &str) -> Outcome<i32>
    {
        let at = int_stat_offset(self.container, name).ok_or_else(|| return not_recorded(name))?;
        return self.word(at).map(u32::cast_signed);
    }

    pub(super) fn set_stat(&mut self, name: &str, value: i32) -> Outcome
    {
        let at = int_stat_offset(self.container, name).ok_or_else(|| return not_recorded(name))?;
        self.write(at, value.cast_unsigned());
        return Ok(());
    }

    /// Set a figure the game only shows and works out again itself, so a save
    /// that does not hold it needs none.
    pub(super) fn show_stat(&mut self, name: &str, value: i32)
    {
        if let Some(at) = int_stat_offset(self.container, name)
        {
            self.write(at, value.cast_unsigned());
        }
    }

    pub(super) fn show_float_stat(&mut self, name: &str, value: f32)
    {
        if let Some(at) = float_stat_offset(self.container, name)
        {
            self.write(at, value.to_bits());
        }
    }

    /// Set or clear one bit of a 64-bit stat.
    pub(super) fn set_wide_bit(&mut self, name: &str, bit: u32, on: bool) -> Outcome
    {
        let (at, bit) = self.wide_word(name, bit)?;
        let word = with_bit(self.word(at)?, bit, on)?;
        self.write(at, word);
        return Ok(());
    }

    pub(super) fn wide_bits(&self, name: &str) -> Outcome<u64>
    {
        let high = u64::from(self.word(self.wide_word(name, WORD_BITS)?.0)?);
        let low = u64::from(self.word(self.wide_word(name, 0)?.0)?);
        return Ok(high.checked_shl(WORD_BITS).unwrap_or(0) | low);
    }

    /// The word a bit of a 64-bit stat is in, and its place there. The high
    /// word is stored first.
    fn wide_word(&self, name: &str, bit: u32) -> Outcome<(usize, u32)>
    {
        let missing = || return not_recorded(name);
        if bit >= WIDE_BITS
        {
            return Err(missing());
        }
        let high = stat_offset(self.container, WIDE_STAT, WIDE_STAT_SIZE, name).ok_or_else(missing)?;
        return match bit.checked_sub(WORD_BITS)
        {
            Some(bit) => Ok((high, bit)),
            None => Ok((high.checked_add(4).ok_or_else(missing)?, bit)),
        };
    }
}

pub(super) fn with_bit(word: u32, bit: u32, on: bool) -> Outcome<u32>
{
    let mask = 1u32
        .checked_shl(bit)
        .ok_or_else(|| return "a flag number is outside its word".to_owned())?;
    return Ok(if on { word | mask } else { word & !mask });
}

pub(super) fn not_recorded(name: &str) -> String
{
    return format!("this save does not record `{name}`, which the game changes along with it");
}
