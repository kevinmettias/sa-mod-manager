//! The words and flags of a command with many of both, read in one pass and asked for by name.

use crate::prelude::{AppError, PathBuf};
use std::collections::{BTreeMap, VecDeque};
use super::{GAME_FLAG, default_game_root_path, usage_error};

/// The flags a command knows.
#[derive(Clone, Copy)]
pub(super) struct KnownFlags
{
    pub(super) with_value: &'static [&'static str],
    pub(super) without: &'static [&'static str],
    /// Those that have a value and may be given several times.
    pub(super) repeated: &'static [&'static str],
}

/// What a command was given.
#[derive(Debug, Default)]
pub(super) struct Given
{
    words: VecDeque<String>,
    values: BTreeMap<String, String>,
    lists: BTreeMap<String, Vec<String>>,
    switches: Vec<String>,
}

impl Given
{
    /// Everything after a lone `--` is a word, whatever it begins with.
    pub(super) fn read(arguments: Vec<String>, known: KnownFlags) -> Result<Self, AppError>
    {
        let mut given = Self::default();
        let mut waiting = arguments.into_iter();
        while let Some(argument) = waiting.next()
        {
            if argument == "--"
            {
                given.words.extend(waiting.by_ref());
            }
            else if known.with_value.contains(&argument.as_str())
            {
                let value = waiting.next().ok_or_else(|| return usage_error(&format!("{argument} needs a value")))?;
                if given.values.insert(argument.clone(), value).is_some()
                {
                    return Err(usage_error(&format!("{argument} is given twice")));
                }
            }
            else if known.repeated.contains(&argument.as_str())
            {
                let value = waiting.next().ok_or_else(|| return usage_error(&format!("{argument} needs a value")))?;
                given.lists.entry(argument).or_default().push(value);
            }
            else if known.without.contains(&argument.as_str())
            {
                given.switches.push(argument);
            }
            else if argument.starts_with("--")
            {
                return Err(usage_error(&format!("unknown flag `{argument}`")));
            }
            else
            {
                given.words.push_back(argument);
            }
        }
        return Ok(given);
    }

    pub(super) fn word(&mut self, what: &str) -> Result<String, AppError>
    {
        return self.words.pop_front().ok_or_else(|| return usage_error(&format!("missing {what}")));
    }

    pub(super) fn next_word(&mut self) -> Option<String>
    {
        return self.words.pop_front();
    }

    /// The words that are left, as one text.
    pub(super) fn rest(&mut self, what: &str) -> Result<String, AppError>
    {
        let rest = Vec::from(std::mem::take(&mut self.words)).join(" ");
        return if rest.is_empty() { Err(usage_error(&format!("missing {what}"))) } else { Ok(rest) };
    }

    pub(super) fn nothing_more(&self) -> Result<(), AppError>
    {
        return self.words.front().map_or(Ok(()), |word| return Err(usage_error(&format!("unexpected argument `{word}`"))));
    }

    pub(super) fn has(&self, flag: &str) -> bool
    {
        return self.switches.iter().any(|given| return given == flag);
    }

    pub(super) fn value(&self, flag: &str) -> Option<&str>
    {
        return self.values.get(flag).map(String::as_str);
    }

    /// Every value of a flag that may be given several times, in their order.
    pub(super) fn all_of(&self, flag: &str) -> &[String]
    {
        return self.lists.get(flag).map_or(&[], Vec::as_slice);
    }

    /// The value of a flag, read by `read`, with the flag in the message when it cannot be.
    pub(super) fn parsed<Value>(&self, flag: &str, read: impl Fn(&str) -> Result<Value, String>) -> Result<Option<Value>, AppError>
    {
        let value = self.value(flag).map(|text| return read(text).map_err(|why| return usage_error(&format!("{flag}: {why}"))));
        return value.transpose();
    }

    pub(super) fn is_json(&self) -> bool
    {
        return self.has("--json");
    }

    pub(super) fn game_root(&self) -> PathBuf
    {
        return self.value(GAME_FLAG).map_or_else(default_game_root_path, PathBuf::from);
    }
}

/// A count, in decimal or as `0x…`.
pub(super) fn count(text: &str) -> Result<usize, String>
{
    return crate::byte_editing::values::parse_place(text).and_then(|count| {
        return usize::try_from(count).map_err(|_| return format!("{text} is too large"));
    });
}
